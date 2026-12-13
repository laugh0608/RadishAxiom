//go:build darwin && arm64

package main

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
	"time"
	"unicode/utf8"
)

// Bound by the case-specific builder to the reviewed guest inputs and worker bytes.
var blockBatch, blockInputSHA, blockWriteArchive, blockReadArchive, blockWriteVM, blockReadVM string

// Digest of the Linux /block-worker, distinct from the signed VM launcher.
var blockWorkerSHA string

const (
	blockArchiveLimit   = 16 << 20
	blockReceiptLimit   = 8 << 10
	blockWorkerID       = 1000
	blockWorkUUID       = "a2b93e7a-8c40-5deb-9f88-bfc944091a04"
	blockRecordsUUID    = "c9d9c92d-5fd1-5179-94f1-560c4f2e5c91"
	blockTimingBatch    = "g0-block-timing-01"
	blockSegmentedBatch = "g0-block-segmented-01"
)

var (
	blockBatchPattern = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,47}$`)
	blockSHA          = regexp.MustCompile(`^[a-f0-9]{64}$`)
	blockBoot         = regexp.MustCompile(`^[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}$`)
)

func blockRole(role string) bool { return role == "block-write" || role == "block-read" }

func checkBlockRegistration(role, root string) error {
	if blockBatch == blockSegmentedBatch || blockWorkerSHA != "" {
		return fmt.Errorf("segmented block v2 is offline only")
	}
	if !blockRole(role) && blockBatch == "" {
		return nil
	}
	if !blockRole(role) || !blockBatchPattern.MatchString(blockBatch) || filepath.Base(root) != blockBatch ||
		blockBatch == "storage-01" || blockBatch == "storage-02" {
		return fmt.Errorf("role unavailable in this storage batch")
	}
	pins := []string{blockInputSHA, blockWriteArchive, blockWriteVM}
	if blockBatch == blockTimingBatch {
		if role != "block-write" || blockReadArchive != "" || blockReadVM != "" {
			return fmt.Errorf("block timing batch requires a writer-only registration")
		}
	} else {
		pins = append(pins, blockReadArchive, blockReadVM)
	}
	for _, pin := range pins {
		if !blockSHA.MatchString(pin) {
			return fmt.Errorf("block batch requires complete input and worker pins")
		}
	}
	return nil
}

type blockBinding struct {
	Batch     string `json:"batch"`
	InputSHA  string `json:"input_disk_sha256"`
	WorkerSHA string `json:"worker_sha256,omitempty"`
}

func pinnedBlockBinding() blockBinding {
	return blockBinding{Batch: blockBatch, InputSHA: blockInputSHA, WorkerSHA: blockWorkerSHA}
}

type blockHandoff struct {
	blockBinding
	handoff
	Input    imageID    `json:"input"`
	Exit     exitRecord `json:"write_exit"`
	Boot     string     `json:"write_boot_id"`
	FrameSHA string     `json:"write_frame_sha256"`
}

func (h blockHandoff) validate() error {
	if err := h.handoff.validate(diskBytes); err != nil {
		return err
	}
	if h.blockBinding != pinnedBlockBinding() || h.Input.SHA != blockInputSHA ||
		h.Input.SHA == h.Sealed.SHA || h.Input.Device != h.Source.Device || h.Input.Inode != h.Source.Inode ||
		h.Input.Bytes != diskBytes || h.Input.Allocated != diskBytes ||
		!h.Exit.confirmed() || !validBlockBoot(h.Boot) || !blockSHA.MatchString(h.FrameSHA) {
		return fmt.Errorf("block handoff does not bind admitted input, write exit and seal")
	}
	return nil
}

func (e exitRecord) confirmed() bool { return e.PID > 0 && e.Exit == 0 && e.Error == "" }

func readProtected(path string, mode os.FileMode, gid uint32, limit int) ([]byte, error) {
	f, err := protected(path, mode, gid)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	raw, err := io.ReadAll(io.LimitReader(f, int64(limit)+1))
	if err != nil {
		return nil, err
	}
	if len(raw) == 0 || len(raw) > limit {
		return nil, fmt.Errorf("%s: outside record size limit", path)
	}
	return raw, nil
}

func blockExit(role string) (exitRecord, error) {
	var result exitRecord
	raw, err := readProtected(records+role+".exit", 0400, 0, 1024)
	if err != nil {
		return result, err
	}
	if err := json.Unmarshal(raw, &result); err != nil || !result.confirmed() {
		return result, fmt.Errorf("%s: no confirmed VM worker exit (%v)", role, err)
	}
	return result, nil
}

func blockFrame(role string) ([]byte, error) {
	return readProtected(records+role+".out", 0440, dedicated, serialLimit(role))
}

func validBlockBoot(boot string) bool {
	return blockBoot.MatchString(boot) && boot != "00000000-0000-0000-0000-000000000000"
}

func oneLineJSON(raw []byte, limit int, dst any) error {
	if len(raw) == 0 || len(raw) > limit || raw[len(raw)-1] != '\n' ||
		bytes.Count(raw, []byte{'\n'}) != 1 || !utf8.Valid(raw) {
		return fmt.Errorf("expected one bounded LF-terminated JSON frame")
	}
	return json.Unmarshal(raw, dst)
}

type blockEnvelope struct {
	Format   string          `json:"format"`
	Role     string          `json:"role"`
	Boot     string          `json:"boot_id"`
	Disk     string          `json:"disk_id"`
	ReadOnly *bool           `json:"read_only"`
	SHA      string          `json:"disk_sha256"`
	Result   json.RawMessage `json:"result"`
	Error    json.RawMessage `json:"error"`
}

func parseBlockFrame(raw []byte, role string) (blockEnvelope, error) {
	var frame blockEnvelope
	if err := oneLineJSON(raw, serialLimit(role), &frame); err != nil {
		return frame, err
	}
	if frame.Format != "radishaxiom-private-g0-storage-v1" || frame.Role != role ||
		!validBlockBoot(frame.Boot) || frame.Disk != "raxc-g0-sample-v1" || frame.ReadOnly == nil ||
		*frame.ReadOnly != (role == "block-read") || !blockSHA.MatchString(frame.SHA) || frame.Error != nil {
		return frame, fmt.Errorf("%s: invalid guest role, disk, boot or failure frame", role)
	}
	return frame, nil
}

type blockPublication struct {
	WorkerExit      int    `json:"worker_exit"`
	WorkerReaped    bool   `json:"worker_reaped"`
	FileSynced      bool   `json:"file_synced"`
	DirectorySynced bool   `json:"directory_synced"`
	Published       []byte `json:"published_base64"`
}

// Decoding into a Go struct alone merges duplicate keys and treats null as
// an absent string. Inspect the top-level keys of the already bounded JSON
// object before comparing its binding to the supervisor's pins.
func checkBlockReceiptKeys(raw []byte, segmented bool) error {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	if token, err := decoder.Token(); err != nil || token != json.Delim('{') {
		return fmt.Errorf("expected a block receipt object")
	}
	seen := make(map[string]bool)
	for decoder.More() {
		token, err := decoder.Token()
		name, ok := token.(string)
		if err != nil || !ok || name != strings.ToLower(name) || seen[name] {
			return fmt.Errorf("invalid or duplicate block receipt field %q", name)
		}
		if !segmented && (name == "worker_sha256" || name == "completed_steps") {
			return fmt.Errorf("v1 receipt contains segmented field %q", name)
		}
		seen[name] = true
		var value json.RawMessage
		if err := decoder.Decode(&value); err != nil {
			return fmt.Errorf("read block receipt field %q: %w", name, err)
		}
	}
	return nil
}

func writePublication(frame blockEnvelope, expected blockBinding) (blockPublication, error) {
	var out blockPublication
	if err := json.Unmarshal(frame.Result, &out); err != nil {
		return out, err
	}
	if out.WorkerExit != 2 || !out.WorkerReaped || !out.FileSynced || !out.DirectorySynced {
		return out, fmt.Errorf("write role lacks worker exit or publication observations")
	}
	var receipt struct {
		blockBinding
		Format  string          `json:"format"`
		Boot    string          `json:"boot_id"`
		Steps   json.RawMessage `json:"completed_steps"`
		Failure struct {
			Offset    int64 `json:"offset"`
			Requested int   `json:"requested"`
		} `json:"first_failure"`
	}
	if err := oneLineJSON(out.Published, blockReceiptLimit, &receipt); err != nil {
		return out, err
	}
	if err := checkBlockReceiptKeys(out.Published, expected.Batch == blockSegmentedBatch); err != nil {
		return out, err
	}
	if receipt.blockBinding != expected || receipt.Boot != frame.Boot {
		return out, fmt.Errorf("published receipt belongs to a different write boot or input")
	}
	if expected.Batch == blockSegmentedBatch {
		var steps struct {
			Prefix int `json:"prefix_16k"`
			Tail   int `json:"tail_4k"`
		}
		if receipt.Format != "radishaxiom-private-g0-block-exhaustion-v2" || !blockSHA.MatchString(expected.WorkerSHA) ||
			json.Unmarshal(receipt.Steps, &steps) != nil || steps.Prefix != 3072 || steps.Tail < 0 || steps.Tail >= 4096 ||
			receipt.Failure.Requested != 4096 || receipt.Failure.Offset != (48<<20)+int64(steps.Tail)*4096 {
			return out, fmt.Errorf("published receipt lacks a bound segmented tail failure")
		}
		// The writer emits both fields even when the tail count is zero.
		canonical, err := json.Marshal(steps)
		if err != nil || !bytes.Equal(canonical, receipt.Steps) {
			return out, fmt.Errorf("noncanonical segmented step counts")
		}
	} else if receipt.Format != "radishaxiom-private-g0-block-exhaustion-v1" || expected.WorkerSHA != "" || receipt.Steps != nil {
		return out, fmt.Errorf("unexpected receipt format or segmented fields for v1")
	}
	return out, nil
}

func confirmBlockRead(frame blockEnvelope, writeBoot string, sealed imageID, published []byte) (string, error) {
	if frame.Boot == writeBoot || frame.SHA != sealed.SHA {
		return "", fmt.Errorf("readback boot or disk does not match independent sealed read")
	}
	var result struct {
		Partitions []struct {
			Label    string `json:"label"`
			UUID     string `json:"uuid"`
			ReadOnly bool   `json:"mount_read_only"`
		} `json:"partitions"`
		Receipt struct {
			UUID string `json:"records_uuid"`
			SHA  string `json:"sha256"`
			Raw  []byte `json:"bytes_base64"`
		} `json:"receipt"`
	}
	if err := json.Unmarshal(frame.Result, &result); err != nil {
		return "", err
	}
	p := result.Partitions
	if len(p) != 2 || p[0].Label != "work" || p[0].UUID != blockWorkUUID || !p[0].ReadOnly ||
		p[1].Label != "records" || p[1].UUID != blockRecordsUUID || !p[1].ReadOnly ||
		result.Receipt.UUID != blockRecordsUUID {
		return "", fmt.Errorf("readback lacks the fixed read-only work and records partitions")
	}
	digest := blockDigest(published)
	if result.Receipt.SHA != digest || !bytes.Equal(published, result.Receipt.Raw) {
		return "", fmt.Errorf("published and read-back receipt bytes or digest differ")
	}
	return digest, nil
}

func blockDigest(raw []byte) string { return fmt.Sprintf("%x", sha256.Sum256(raw)) }

func writeBlock(ctx context.Context, ticket *os.File) error {
	var space syscall.Statfs_t
	if err := syscall.Statfs(base+"/sealed", &space); err != nil {
		return err
	}
	if space.Bavail*uint64(space.Bsize) < diskBytes+(1<<20) {
		return fmt.Errorf("insufficient room for a full seal and receipts")
	}
	for _, path := range []string{base + "/staging", records} {
		var volume syscall.Statfs_t
		if err := syscall.Statfs(path, &volume); err != nil {
			return err
		}
		if volume.Fsid != space.Fsid {
			return fmt.Errorf("different storage filesystem at %s", path)
		}
	}
	entries, err := os.ReadDir(base + "/sealed")
	if err != nil {
		return err
	}
	if len(entries) != 0 {
		return fmt.Errorf("expected empty sealed directory")
	}
	src, err := protected(stageDisk, 0440, dedicated)
	if err != nil {
		return err
	}
	defer src.Close()
	initial, err := image(src, nil, diskBytes, fullAllocation)
	if err != nil {
		return err
	}
	if initial.Device <= 0 || initial.SHA != blockInputSHA {
		return fmt.Errorf("formatted input has invalid device identity or differs from the batch SHA-256")
	}
	if err := src.Chmod(0660); err != nil {
		return err
	}
	runErr := child(ctx, "block-write", "vm-block-write", nil, ticket, 130*time.Second)
	if err := errors.Join(runErr, src.Chmod(0440)); err != nil {
		return err
	}
	exit, err := blockExit("block-write")
	if err != nil {
		return err
	}
	if blockBatch == blockTimingBatch {
		return fmt.Errorf("block timing instance exited; collect its diagnostic serial frame")
	}
	raw, err := blockFrame("block-write")
	if err != nil {
		return err
	}
	frame, err := parseBlockFrame(raw, "block-write")
	if err != nil {
		return err
	}
	expected := pinnedBlockBinding()
	if _, err := writePublication(frame, expected); err != nil {
		return err
	}
	dst, err := sharedFile(pendingDisk)
	if err != nil {
		return err
	}
	source, err := writePending(src, dst, diskBytes)
	if err != nil {
		return err
	}
	sealed, err := readDisk(pendingDisk, fullAllocation)
	if err != nil {
		return err
	}
	h := blockHandoff{expected, handoff{source, sealed}, initial, exit, frame.Boot, blockDigest(raw)}
	if err := h.validate(); err != nil {
		return err
	}
	if frame.SHA != sealed.SHA {
		return fmt.Errorf("write guest and host seal disagree on the whole-disk SHA-256")
	}
	if err := publish(pendingDisk, sealedDisk); err != nil {
		return err
	}
	return record("block-write.ok", h)
}

func readBlockHandoff() (blockHandoff, error) {
	var written blockHandoff
	ticket, err := protected(records+"block-write.attempt", 0400, 0)
	if err != nil {
		return written, err
	}
	defer ticket.Close()
	if err := finishedAttempt(ticket, records, "block-write"); err != nil {
		return written, err
	}
	raw, err := readProtected(records+"block-write.ok", 0400, 0, 2048)
	if err != nil {
		return written, err
	}
	if err := json.Unmarshal(raw, &written); err != nil {
		return written, err
	}
	return written, written.validate()
}

func readBlock(ctx context.Context, ticket *os.File, written blockHandoff) error {
	exit, err := blockExit("block-write")
	if err != nil {
		return err
	}
	raw, err := blockFrame("block-write")
	if err != nil {
		return err
	}
	if exit != written.Exit || blockDigest(raw) != written.FrameSHA {
		return fmt.Errorf("write exit or serial frame differs from sealed handoff")
	}
	writeFrame, err := parseBlockFrame(raw, "block-write")
	if err != nil {
		return err
	}
	if writeFrame.Boot != written.Boot || writeFrame.SHA != written.Sealed.SHA {
		return fmt.Errorf("write boot or disk digest differs from sealed handoff")
	}
	out, err := writePublication(writeFrame, written.blockBinding)
	if err != nil {
		return err
	}
	before, err := matchSealed(written.Sealed)
	if err != nil {
		return err
	}
	if err := child(ctx, "block-read", "vm-block-read", nil, ticket, 95*time.Second); err != nil {
		return err
	}
	// The worker exited zero only after its own instance stopped and the serial pipe reached EOF.
	after, err := matchSealed(written.Sealed)
	if err != nil {
		return err
	}
	raw, err = blockFrame("block-read")
	if err != nil {
		return err
	}
	frame, err := parseBlockFrame(raw, "block-read")
	if err != nil {
		return err
	}
	digest, err := confirmBlockRead(frame, written.Boot, before, out.Published)
	if err != nil {
		return err
	}
	if err := record("block-expected.json", struct {
		blockBinding
		UID int `json:"worker_uid"`
		GID int `json:"worker_gid"`
	}{written.blockBinding, blockWorkerID, blockWorkerID}); err != nil {
		return err
	}
	if err := recordFile("block-published.json", func(w io.Writer) error {
		_, err := w.Write(out.Published)
		return err
	}); err != nil {
		return err
	}
	return record("block-read.ok", blockCollector{
		blockBinding: written.blockBinding, WriteBoot: written.Boot, ReadBoot: frame.Boot,
		WorkerExit: out.WorkerExit, WorkerReaped: out.WorkerReaped, FileSynced: out.FileSynced,
		DirectorySynced: out.DirectorySynced, WriteStopped: true, ReadStopped: true, ReadOnly: *frame.ReadOnly,
		RecordsUUID: blockRecordsUUID, DiskSHA: frame.SHA, ReceiptSHA: digest, Before: before, After: after,
	})
}

type blockCollector struct {
	blockBinding
	WriteBoot       string  `json:"write_boot_id"`
	ReadBoot        string  `json:"read_boot_id"`
	WorkerExit      int     `json:"worker_exit"`
	WorkerReaped    bool    `json:"worker_reaped"`
	WriteStopped    bool    `json:"write_stopped"`
	ReadStopped     bool    `json:"read_stopped"`
	FileSynced      bool    `json:"file_synced"`
	DirectorySynced bool    `json:"directory_synced"`
	ReadOnly        bool    `json:"read_only"`
	RecordsUUID     string  `json:"read_records_uuid"`
	DiskSHA         string  `json:"read_disk_sha256"`
	ReceiptSHA      string  `json:"receipt_sha256"`
	Before          imageID `json:"sealed_before"`
	After           imageID `json:"sealed_after"`
}
