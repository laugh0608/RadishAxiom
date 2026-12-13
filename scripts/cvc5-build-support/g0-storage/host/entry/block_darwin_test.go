//go:build darwin && arm64

package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

func TestBlockReservationRequiresFinishedWrite(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "block-write.attempt")
	writer, err := claim(path)
	if err != nil {
		t.Fatal(err)
	}
	defer writer.Close()
	reader, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer reader.Close()
	if err := finishedAttempt(reader, dir, "block-write"); !errors.Is(err, syscall.EWOULDBLOCK) {
		t.Fatal("accepted live writer", err)
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	if err := finishedAttempt(reader, dir, "block-write"); err != nil {
		t.Fatal(err)
	}
	scratchFile(t, filepath.Join(dir, "block-write.failed.pending"))
	if err := finishedAttempt(reader, dir, "block-write"); err == nil {
		t.Fatal("accepted failed writer")
	}
	if _, err := claim(path); !errors.Is(err, os.ErrExist) {
		t.Fatal("accepted second write", err)
	}
}

func TestLegacyRegistrationRejectsBlockRoles(t *testing.T) {
	for _, role := range []string{"block-write", "block-read"} {
		if err := checkBlockRegistration(role, base); err == nil {
			t.Fatalf("legacy build accepted %s", role)
		}
	}
}

func TestBlockTimingRegistrationAllowsOnlyItsWriter(t *testing.T) {
	oldBatch, oldInput, oldWriteArchive, oldWriteVM := blockBatch, blockInputSHA, blockWriteArchive, blockWriteVM
	oldReadArchive, oldReadVM := blockReadArchive, blockReadVM
	t.Cleanup(func() {
		blockBatch, blockInputSHA, blockWriteArchive, blockWriteVM = oldBatch, oldInput, oldWriteArchive, oldWriteVM
		blockReadArchive, blockReadVM = oldReadArchive, oldReadVM
	})
	pin := strings.Repeat("a", 64)
	blockBatch, blockInputSHA, blockWriteArchive, blockWriteVM = blockTimingBatch, pin, pin, pin
	blockReadArchive, blockReadVM = "", ""
	root := filepath.Join(filepath.Dir(base), blockTimingBatch)
	if err := checkBlockRegistration("block-write", root); err != nil {
		t.Fatal(err)
	}
	for _, role := range []string{"prepare", "read", "block-read"} {
		if err := checkBlockRegistration(role, root); err == nil {
			t.Fatalf("timing storage entry accepted %s", role)
		}
	}
	if err := checkBlockRegistration("block-write", filepath.Join(filepath.Dir(base), "g0-block-01")); err == nil {
		t.Fatal("timing storage entry accepted another batch root")
	}
	blockReadArchive, blockReadVM = pin, pin
	if err := checkBlockRegistration("block-write", root); err == nil {
		t.Fatal("timing storage entry accepted read artifacts")
	}
}

func TestFreshBlockPreparationRegistration(t *testing.T) {
	oldBatch, oldWorker := prepareForBlockBatch, prepareVM
	t.Cleanup(func() { prepareForBlockBatch, prepareVM = oldBatch, oldWorker })
	prepareForBlockBatch, prepareVM = "g0-block-01", strings.Repeat("a", 64)
	root := "/private/var/db/radishaxiom/ax-b01-g0/g0-block-01-prepare"
	if err := checkStorageRegistration("prepare", root); err != nil {
		t.Fatal(err)
	}
	for _, role := range []string{"read", "block-write", "block-read"} {
		if err := checkStorageRegistration(role, root); err == nil {
			t.Fatalf("preparation entry accepted %s", role)
		}
	}
	for _, suffix := range []string{"storage-02", prepareForBlockBatch, "g0-block-02-prepare"} {
		if err := checkStorageRegistration("prepare", filepath.Join(filepath.Dir(root), suffix)); err == nil {
			t.Fatalf("preparation entry accepted root %s", suffix)
		}
	}
	prepareVM = ""
	if err := checkStorageRegistration("prepare", root); err == nil {
		t.Fatal("preparation entry accepted a missing worker pin")
	}
}

func TestSerialCaptureRoleLimits(t *testing.T) {
	for _, tc := range []struct {
		role  string
		limit int
	}{
		{"prepare", 8192}, {"read", 8192}, {"block-write", 16384}, {"block-read", 16384},
	} {
		t.Run(tc.role, func(t *testing.T) {
			f := scratchFile(t, filepath.Join(t.TempDir(), "capture"))
			out := boundedFile{f, serialLimit(tc.role)}
			data := bytes.Repeat([]byte{'x'}, tc.limit)
			if n, err := out.Write(data); n != tc.limit || err != nil {
				t.Fatalf("failed at limit: %d, %v", n, err)
			}
			if n, err := out.Write([]byte{'y'}); n != 0 || err == nil {
				t.Fatalf("accepted overflow: %d, %v", n, err)
			}
			actual, err := os.ReadFile(f.Name())
			if err != nil || !bytes.Equal(actual, data) {
				t.Fatal("changed captured bytes", err)
			}
		})
	}
}

func blockJSON(t *testing.T, v any) []byte {
	t.Helper()
	raw, err := json.Marshal(v)
	if err != nil {
		t.Fatal(err)
	}
	return append(raw, '\n')
}

func TestBlockFramesBindPublishedBytesAndSeparateBoot(t *testing.T) {
	binding := blockBinding{"g0-block-example", strings.Repeat("a", 64)}
	const writer = "11111111-1111-4111-8111-111111111111"
	const reader = "22222222-2222-4222-8222-222222222222"
	sealed := imageID{1, 2, diskBytes, diskBytes, strings.Repeat("b", 64)}
	published := blockJSON(t, map[string]any{
		"format": "radishaxiom-private-g0-block-exhaustion-v1", "boot_id": writer,
		"batch": binding.Batch, "input_disk_sha256": binding.InputSHA,
	})
	// Exercise Base64 capture above the old limit while preserving exactly one LF.
	published = append(bytes.Repeat([]byte{' '}, 8192-len(published)), published...)
	writeRO, readRO := false, true
	format := "radishaxiom-private-g0-storage-v1"
	writeFrame := blockEnvelope{Format: format, Role: "block-write", Boot: writer, Disk: "raxc-g0-sample-v1",
		ReadOnly: &writeRO, SHA: sealed.SHA,
		Result: blockJSON(t, blockPublication{2, true, true, true, published})}
	// The guest omits error on success and emits exactly one JSON line.
	writeRaw := func(frame blockEnvelope) []byte {
		t.Helper()
		row := map[string]any{
			"format": frame.Format, "role": frame.Role, "boot_id": frame.Boot, "disk_id": frame.Disk,
			"read_only": frame.ReadOnly, "disk_sha256": frame.SHA, "result": frame.Result,
		}
		if frame.Error != nil {
			row["error"] = frame.Error
		}
		return blockJSON(t, row)
	}
	serial := writeRaw(writeFrame)
	got, err := parseBlockFrame(serial, "block-write")
	if err != nil {
		t.Fatal(err)
	}
	out, err := writePublication(got, binding)
	if err != nil || !bytes.Equal(out.Published, published) {
		t.Fatal("changed published bytes", err)
	}
	if len(serial) <= 8192 {
		t.Fatal("fixture did not cross legacy frame limit")
	}
	for _, tc := range []struct {
		name string
		edit func(*blockEnvelope)
	}{
		{"legacy role", func(f *blockEnvelope) { f.Role = "prepare" }},
		{"zero boot", func(f *blockEnvelope) { f.Boot = "00000000-0000-0000-0000-000000000000" }},
		{"wrong disk", func(f *blockEnvelope) { f.Disk = "other" }},
		{"unknown access", func(f *blockEnvelope) { f.ReadOnly = nil }},
		{"guest error", func(f *blockEnvelope) { f.Error = json.RawMessage(`"publish failed"`) }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f := writeFrame
			tc.edit(&f)
			if _, err := parseBlockFrame(writeRaw(f), "block-write"); err == nil {
				t.Fatal("accepted invalid write frame")
			}
		})
	}
	for _, serial := range [][]byte{serial[:len(serial)-1], append(bytes.Repeat([]byte{' '}, 16385-len(serial)), serial...)} {
		if _, err := parseBlockFrame(serial, "block-write"); err == nil {
			t.Fatal("accepted malformed write frame boundary")
		}
	}
	if _, err := writePublication(got, blockBinding{"other", binding.InputSHA}); err == nil {
		t.Fatal("accepted publication from different batch")
	}
	failedWorker := writeFrame
	failedWorker.Result = blockJSON(t, blockPublication{1, true, true, true, published})
	if _, err := writePublication(failedWorker, binding); err == nil {
		t.Fatal("accepted publication after a worker error exit")
	}
	noSync := writeFrame
	noSync.Result = blockJSON(t, blockPublication{2, true, true, false, published})
	if _, err := writePublication(noSync, binding); err == nil {
		t.Fatal("accepted unsynced publication")
	}
	capture := map[string]any{"records_uuid": blockRecordsUUID, "sha256": blockDigest(published), "bytes_base64": published}
	partitions := []map[string]any{
		{"label": "work", "uuid": blockWorkUUID, "mount_read_only": true},
		{"label": "records", "uuid": blockRecordsUUID, "mount_read_only": true},
	}
	result := map[string]any{"partitions": partitions, "receipt": capture}
	readFrame := blockEnvelope{Format: format, Role: "block-read", Boot: reader, Disk: writeFrame.Disk,
		ReadOnly: &readRO, SHA: sealed.SHA, Result: blockJSON(t, result)}
	got, err = parseBlockFrame(writeRaw(readFrame), "block-read")
	if err != nil {
		t.Fatal(err)
	}
	if digest, err := confirmBlockRead(got, writer, sealed, out.Published); err != nil || digest != blockDigest(published) {
		t.Fatal("independent read did not bind exact bytes", err)
	}
	if _, err := confirmBlockRead(got, reader, sealed, out.Published); err == nil {
		t.Fatal("accepted same boot")
	}
	different := sealed
	different.SHA = binding.InputSHA
	if _, err := confirmBlockRead(got, writer, different, out.Published); err == nil {
		t.Fatal("accepted different disk digest")
	}
	changed := bytes.Clone(published)
	changed[0] = '\t'
	for _, tc := range []struct {
		key string
		row map[string]any
		bad any
	}{
		{"bytes_base64", capture, changed},
		{"sha256", capture, binding.InputSHA},
		{"records_uuid", capture, blockWorkUUID},
		{"mount_read_only", partitions[1], false},
	} {
		previous := tc.row[tc.key]
		tc.row[tc.key] = tc.bad
		got.Result = blockJSON(t, result)
		if _, err := confirmBlockRead(got, writer, sealed, out.Published); err == nil {
			t.Fatalf("accepted changed %s", tc.key)
		}
		tc.row[tc.key] = previous
	}
}

func TestBlockHandoffBindsInputWriteExitAndSeal(t *testing.T) {
	previousBatch, previousSHA := blockBatch, blockInputSHA
	t.Cleanup(func() { blockBatch, blockInputSHA = previousBatch, previousSHA })
	blockBatch, blockInputSHA = "g0-block-example", strings.Repeat("a", 64)
	digest := strings.Repeat("b", 64)
	valid := blockHandoff{
		blockBinding: blockBinding{blockBatch, blockInputSHA},
		handoff:      handoff{imageID{1, 2, diskBytes, diskBytes / 2, digest}, imageID{1, 3, diskBytes, diskBytes, digest}},
		Input:        imageID{1, 2, diskBytes, diskBytes, blockInputSHA},
		Exit:         exitRecord{PID: 27},
		Boot:         "11111111-1111-4111-8111-111111111111",
		FrameSHA:     strings.Repeat("c", 64),
	}
	if err := valid.validate(); err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		name string
		edit func(*blockHandoff)
	}{
		{"unobserved exit", func(h *blockHandoff) { h.Exit.PID = 0 }},
		{"failed exit", func(h *blockHandoff) { h.Exit.Exit = 1 }},
		{"failed capture", func(h *blockHandoff) { h.Exit.Error = "limit" }},
		{"wrong input", func(h *blockHandoff) { h.Input.SHA = digest }},
		{"unchanged disk", func(h *blockHandoff) { h.Source.SHA, h.Sealed.SHA = blockInputSHA, blockInputSHA }},
		{"substituted staging file", func(h *blockHandoff) { h.Input.Inode++ }},
		{"sparse seal", func(h *blockHandoff) { h.Sealed.Allocated -= 512 }},
		{"missing serial digest", func(h *blockHandoff) { h.FrameSHA = "" }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			h := valid
			tc.edit(&h)
			if err := h.validate(); err == nil {
				t.Fatal("accepted invalid write handoff")
			}
		})
	}
}
