//go:build linux || darwin

package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"regexp"
	"strings"
	"syscall"
	"time"
)

const (
	blockWorkerID          = 1000
	blockWorkerFD          = 3
	blockWorkerDuration    = 60 * time.Second
	blockWorkerFormat      = "radishaxiom-private-g0-block-worker-v1"
	segmentedWorkerFormat  = "radishaxiom-private-g0-block-worker-v2"
	segmentedBlockBatch    = "g0-block-segmented-01"
	blockReceiptFormat     = "radishaxiom-private-g0-block-exhaustion-v1"
	segmentedReceiptFormat = "radishaxiom-private-g0-block-exhaustion-v2"
	blockWorkerLimit       = 2048
	blockRecordsReserve    = 32768
)

var blockWriteDigestPattern = regexp.MustCompile(`^[a-f0-9]{64}$`)

type blockWorkerReport struct {
	Format               string               `json:"format"`
	Batch                string               `json:"batch,omitempty"`
	Device               uint64               `json:"device"`
	Inode                uint64               `json:"inode"`
	RecordsWriteErrno    int                  `json:"records_write_errno"`
	RecordsWriteFDAbsent bool                 `json:"records_write_fd_absent"`
	BlockDeviceDenied    bool                 `json:"block_device_write_denied"`
	RemountDenied        bool                 `json:"remount_denied"`
	Observation          blockWorkObservation `json:"observation"`
	Error                string               `json:"error,omitempty"`
}

type blockWriteCounts struct {
	BlockBytes      int    `json:"block_bytes"`
	AvailableBlocks uint64 `json:"available_blocks"`
	FreeInodes      uint64 `json:"free_inodes"`
}

type blockWriteVolume struct {
	UUID      string           `json:"uuid"`
	Device    string           `json:"device"`
	Before    blockWriteCounts `json:"before"`
	AtFailure blockWriteCounts `json:"at_failure"`
}

type blockWriteWorkerEvidence struct {
	UID                  int    `json:"uid"`
	GID                  int    `json:"gid"`
	FileDevice           string `json:"file_device"`
	RecordsWriteErrno    int    `json:"records_write_errno"`
	RecordsControlSeen   bool   `json:"records_control_seen"`
	RecordsWriteFDAbsent bool   `json:"records_write_fd_absent"`
	BlockDeviceDenied    bool   `json:"block_device_write_denied"`
	RemountDenied        bool   `json:"remount_denied"`
	WriteAliasAbsent     bool   `json:"write_alias_absent"`
}

type blockWriteReceipt struct {
	Format       string                   `json:"format"`
	Batch        string                   `json:"batch"`
	Boot         string                   `json:"boot_id"`
	InputSHA256  string                   `json:"input_disk_sha256"`
	WorkerSHA256 string                   `json:"worker_sha256,omitempty"`
	Steps        *blockStepCounts         `json:"completed_steps,omitempty"`
	Worker       blockWriteWorkerEvidence `json:"worker"`
	Work         blockWriteVolume         `json:"work"`
	Records      blockWriteVolume         `json:"records"`
	Failure      blockWorkFailure         `json:"first_failure"`
}

type blockWriteResult struct {
	WorkerFrame        []byte            `json:"worker_frame_base64,omitempty"`
	WorkerStderr       []byte            `json:"worker_stderr_base64,omitempty"`
	WorkerExit         *int              `json:"worker_exit,omitempty"`
	WorkerReaped       bool              `json:"worker_reaped"`
	RecordsControlSeen bool              `json:"records_control_seen"`
	WriteAliasAbsent   bool              `json:"write_alias_absent"`
	Work               blockWriteVolume  `json:"work"`
	Records            blockWriteVolume  `json:"records"`
	RecordsAfter       *blockWriteCounts `json:"records_after_publish,omitempty"`
	FileSynced         bool              `json:"file_synced"`
	DirectorySynced    bool              `json:"directory_synced"`
	Published          []byte            `json:"published_base64,omitempty"`
}

func blockPermissionDenied(errno int) bool {
	return errno == int(syscall.EACCES) || errno == int(syscall.EPERM)
}

func makeBlockWriteReceipt(batch, boot, inputSHA, workerSHA string, out blockWriteResult, workDevice, workInode uint64) ([]byte, error) {
	if !out.WorkerReaped || out.WorkerExit == nil || *out.WorkerExit != 2 || len(out.WorkerStderr) != 0 {
		return nil, fmt.Errorf("work process did not exit with a complete observation")
	}
	if !out.RecordsControlSeen || !out.WriteAliasAbsent {
		return nil, fmt.Errorf("missing recorder control object or mount alias observation")
	}
	var worker blockWorkerReport
	if len(out.WorkerFrame) > blockWorkerLimit {
		return nil, fmt.Errorf("worker report exceeds its frame limit")
	}
	if err := json.Unmarshal(out.WorkerFrame, &worker); err != nil {
		return nil, fmt.Errorf("decode worker report: %w", err)
	}
	canonical, err := json.Marshal(worker)
	if err != nil || !bytes.Equal(append(canonical, '\n'), out.WorkerFrame) {
		return nil, fmt.Errorf("invalid worker report framing")
	}
	if worker.Device != workDevice || worker.Inode != workInode || worker.Error != "" ||
		!blockPermissionDenied(worker.RecordsWriteErrno) || !worker.RecordsWriteFDAbsent || !worker.BlockDeviceDenied || !worker.RemountDenied {
		return nil, fmt.Errorf("invalid worker identity, status or access observations")
	}
	obs := worker.Observation
	f := obs.FirstFailure
	workBytes := int64(partitions[0].sectors) * sectorSize
	format := blockReceiptFormat
	if batch == segmentedBlockBatch {
		// Use the digest checked against /block-worker before mounting. A
		// worker cannot supply its own identity or select the receipt version.
		if worker.Format != segmentedWorkerFormat || worker.Batch != batch ||
			!blockWriteDigestPattern.MatchString(workerSHA) || !blockWriteDigestPattern.MatchString(inputSHA) {
			return nil, fmt.Errorf("invalid segmented worker binding")
		}
		steps := obs.Steps
		if steps == nil || steps.Prefix != blockPrefixBytes/blockPrefixStep ||
			steps.Tail < 0 || int64(steps.Tail) >= (workBytes-blockPrefixBytes)/blockWorkBytes ||
			obs.CompletedBlocks != steps.Prefix*(blockPrefixStep/blockWorkBytes)+steps.Tail {
			return nil, fmt.Errorf("segmented steps do not support a tail failure")
		}
		format = segmentedReceiptFormat
	} else {
		if worker.Format != blockWorkerFormat || worker.Batch != "" || obs.Steps != nil {
			return nil, fmt.Errorf("unexpected worker format, batch or steps for v1")
		}
		workerSHA = ""
	}
	if f == nil || f.Errno != int(syscall.ENOSPC) || f.ReturnValue != -1 || f.Requested != blockWorkBytes ||
		obs.CompletedBlocks < 0 || int64(obs.CompletedBlocks) >= workBytes/blockWorkBytes ||
		f.Offset != int64(obs.CompletedBlocks)*blockWorkBytes || obs.AllocatedSectors < f.Offset/sectorSize ||
		obs.AllocatedSectors > int64(partitions[0].sectors) ||
		!(f.Operation == "write" && f.Written == 0 || f.Operation == "fsync" && f.Written == blockWorkBytes) {
		return nil, fmt.Errorf("first incomplete allocation is not a bound ENOSPC")
	}
	if out.Work.Before.AvailableBlocks == 0 || out.Work.AtFailure.AvailableBlocks != 0 || out.Work.AtFailure.FreeInodes == 0 ||
		out.Work.Before.FreeInodes != out.Work.AtFailure.FreeInodes {
		return nil, fmt.Errorf("work counts do not support a block-only failure")
	}
	if out.Records.Before != out.Records.AtFailure || out.Records.AtFailure.AvailableBlocks < blockRecordsReserve ||
		out.Records.AtFailure.FreeInodes == 0 {
		return nil, fmt.Errorf("records counts changed during the work or lack independent reserve")
	}
	row := blockWriteReceipt{
		Format: format, Batch: batch, Boot: boot, InputSHA256: inputSHA, WorkerSHA256: workerSHA, Steps: obs.Steps,
		Worker: blockWriteWorkerEvidence{
			UID: blockWorkerID, GID: blockWorkerID, FileDevice: out.Work.Device, RecordsWriteErrno: worker.RecordsWriteErrno,
			RecordsControlSeen: true, RecordsWriteFDAbsent: true, BlockDeviceDenied: true, RemountDenied: true, WriteAliasAbsent: true,
		},
		Work: out.Work, Records: out.Records, Failure: *f,
	}
	raw, err := json.Marshal(row)
	if err != nil || len(raw) >= storageFrameLimit {
		return nil, fmt.Errorf("cannot encode bounded block-exhaustion receipt")
	}
	return append(raw, '\n'), nil
}

func publishBlockWrite(dir, pending *os.File, raw []byte, out *blockWriteResult, renameExclusive func(uintptr) error) error {
	if n, err := pending.Write(raw); err != nil || n != len(raw) {
		return errors.Join(fmt.Errorf("write records receipt %d/%d", n, len(raw)), err)
	}
	if err := pending.Sync(); err != nil {
		return fmt.Errorf("sync pending receipt: %w", err)
	}
	out.FileSynced = true
	if err := renameExclusive(dir.Fd()); err != nil {
		return fmt.Errorf("publish receipt exclusively: %w", err)
	}
	if err := dir.Sync(); err != nil {
		return fmt.Errorf("sync published receipt directory: %w", err)
	}
	out.DirectorySynced, out.Published = true, raw
	return nil
}

func checkBlockWriteMounts(table, workDevice, recordsDevice string) error {
	if workDevice == "" || recordsDevice == "" || workDevice == recordsDevice {
		return fmt.Errorf("block fixture needs distinct mount devices")
	}
	wanted := map[string]string{workDevice: blockWorkMount, recordsDevice: blockRecordsMount}
	seen := map[string]bool{}
	for _, line := range strings.Split(strings.TrimSuffix(table, "\n"), "\n") {
		cols := strings.Fields(line)
		if len(cols) < 10 {
			return fmt.Errorf("invalid mountinfo row")
		}
		path, relevant := wanted[cols[2]]
		if !relevant {
			continue
		}
		if seen[cols[2]] || cols[3] != "/" || cols[4] != path || !strings.HasPrefix(cols[5], "rw,") {
			return fmt.Errorf("unexpected mount or alias for device %s", cols[2])
		}
		seen[cols[2]] = true
	}
	if len(seen) != len(wanted) {
		return fmt.Errorf("missing block fixture mounts")
	}
	return nil
}
