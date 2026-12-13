//go:build linux || darwin

package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

func blockWriteFixture(t *testing.T) (blockWriteResult, blockWorkerReport) {
	t.Helper()
	worker := blockWorkerReport{
		Format: blockWorkerFormat, Device: 17, Inode: 21, RecordsWriteErrno: int(syscall.EACCES),
		RecordsWriteFDAbsent: true, BlockDeviceDenied: true, RemountDenied: true,
		Observation: blockWorkObservation{
			CompletedBlocks: 2, AllocatedSectors: 16,
			FirstFailure: &blockWorkFailure{Operation: "write", Errno: int(syscall.ENOSPC), ReturnValue: -1, Offset: 8192, Requested: 4096},
		},
	}
	raw, err := json.Marshal(worker)
	if err != nil {
		t.Fatal(err)
	}
	exit := 2
	return blockWriteResult{
		WorkerFrame: append(raw, '\n'), WorkerExit: &exit, WorkerReaped: true, RecordsControlSeen: true, WriteAliasAbsent: true,
		Work: blockWriteVolume{
			UUID: partitions[0].fsUUID, Device: "252:1",
			Before: blockWriteCounts{4096, 2, 4083}, AtFailure: blockWriteCounts{4096, 0, 4083},
		},
		Records: blockWriteVolume{
			UUID: partitions[1].fsUUID, Device: "252:2",
			Before: blockWriteCounts{4096, 42719, 12146}, AtFailure: blockWriteCounts{4096, 42719, 12146},
		},
	}, worker
}

func TestBlockWriteReceiptBindsWorkerToIndependentCounts(t *testing.T) {
	out, _ := blockWriteFixture(t)
	boot := "11111111-1111-4111-8111-111111111111"
	inputSHA := strings.Repeat("a", 64)
	raw, err := makeBlockWriteReceipt("g0-block-example", boot, inputSHA, strings.Repeat("b", 64), out, 17, 21)
	if err != nil || !bytes.HasSuffix(raw, []byte{'\n'}) || len(raw) > storageFrameLimit {
		t.Fatalf("failed to encode bounded receipt: %v", err)
	}
	var got blockWriteReceipt
	if err := json.Unmarshal(raw, &got); err != nil {
		t.Fatal(err)
	}
	if got.Format != "radishaxiom-private-g0-block-exhaustion-v1" || got.Batch != "g0-block-example" ||
		got.Boot != boot || got.InputSHA256 != inputSHA || got.Work != out.Work || got.Records != out.Records ||
		bytes.Contains(raw, []byte(`"worker_sha256"`)) || bytes.Contains(raw, []byte(`"completed_steps"`)) ||
		got.Worker.FileDevice != out.Work.Device || !got.Worker.WriteAliasAbsent || !got.Worker.RecordsControlSeen ||
		got.Failure.Offset != 8192 || got.Failure.Errno != int(syscall.ENOSPC) || got.Failure.Written != 0 {
		t.Fatalf("wrong receipt fields: %+v", got)
	}
}

func TestSegmentedReceiptRejectsMismatchedWorkerObservations(t *testing.T) {
	for _, tc := range []struct {
		name   string
		change func(*blockWorkerReport)
	}{
		{"v1 format", func(w *blockWorkerReport) { w.Format = blockWorkerFormat }},
		{"another batch", func(w *blockWorkerReport) { w.Batch = "other" }},
		{"late ENOSPC despite exit 2", func(w *blockWorkerReport) { w.Error = context.DeadlineExceeded.Error() }},
		{"missing counts", func(w *blockWorkerReport) { w.Observation.Steps = nil }},
		{"one fewer large step with same bytes", func(w *blockWorkerReport) {
			w.Observation.Steps.Prefix--
			w.Observation.Steps.Tail += 4
		}},
		{"failed step counted", func(w *blockWorkerReport) { w.Observation.Steps.Tail++ }},
		{"steps used as blocks", func(w *blockWorkerReport) { w.Observation.CompletedBlocks = 3072 }},
		{"wrong offset", func(w *blockWorkerReport) { w.Observation.FirstFailure.Offset -= 4096 }},
		{"short allocation", func(w *blockWorkerReport) { w.Observation.AllocatedSectors-- }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			out, w := blockWriteFixture(t)
			w.Format, w.Batch = segmentedWorkerFormat, segmentedBlockBatch
			w.Observation = blockWorkObservation{
				CompletedBlocks: 12288, AllocatedSectors: 98304, Steps: &blockStepCounts{3072, 0},
				FirstFailure: &blockWorkFailure{"write", int(syscall.ENOSPC), -1, 48 << 20, 4096, 0},
			}
			out.Work.Before.AvailableBlocks = 12288
			tc.change(&w)
			frame, err := json.Marshal(w)
			if err != nil {
				t.Fatal(err)
			}
			out.WorkerFrame = append(frame, '\n')
			if raw, err := makeBlockWriteReceipt(segmentedBlockBatch, "boot", strings.Repeat("a", 64),
				strings.Repeat("c", 64), out, 17, 21); err == nil || raw != nil {
				t.Fatal("accepted mismatched v2 observation")
			}
		})
	}
}

func TestBlockWriteReceiptRejectsIncompleteOrMisattributedFailure(t *testing.T) {
	for _, tc := range []struct {
		name   string
		change func(*blockWriteResult, *blockWorkerReport)
	}{
		{"worker error exit", func(out *blockWriteResult, _ *blockWorkerReport) { *out.WorkerExit = 1 }},
		{"late ENOSPC despite exit 2", func(_ *blockWriteResult, w *blockWorkerReport) { w.Error = context.DeadlineExceeded.Error() }},
		{"v2 format", func(_ *blockWriteResult, w *blockWorkerReport) { w.Format = segmentedWorkerFormat }},
		{"v2 batch", func(_ *blockWriteResult, w *blockWorkerReport) { w.Batch = segmentedBlockBatch }},
		{"v2 counts", func(_ *blockWriteResult, w *blockWorkerReport) { w.Observation.Steps = &blockStepCounts{} }},
		{"unreaped worker", func(out *blockWriteResult, _ *blockWorkerReport) { out.WorkerReaped = false }},
		{"missing control", func(out *blockWriteResult, _ *blockWorkerReport) { out.RecordsControlSeen = false }},
		{"unverified aliases", func(out *blockWriteResult, _ *blockWorkerReport) { out.WriteAliasAbsent = false }},
		{"wrong inode", func(_ *blockWriteResult, worker *blockWorkerReport) { worker.Inode++ }},
		{"wrong offset", func(_ *blockWriteResult, worker *blockWorkerReport) { worker.Observation.FirstFailure.Offset = 0 }},
		{"failed access probe", func(_ *blockWriteResult, worker *blockWorkerReport) { worker.RecordsWriteErrno = int(syscall.ENOENT) }},
		{"quota error", func(_ *blockWriteResult, worker *blockWorkerReport) {
			worker.Observation.FirstFailure.Errno = int(syscall.EDQUOT)
		}},
		{"space still available", func(out *blockWriteResult, _ *blockWorkerReport) { out.Work.AtFailure.AvailableBlocks++ }},
		{"changed work inodes", func(out *blockWriteResult, _ *blockWorkerReport) { out.Work.AtFailure.FreeInodes-- }},
		{"changed records allocation", func(out *blockWriteResult, _ *blockWorkerReport) { out.Records.AtFailure.AvailableBlocks-- }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			out, worker := blockWriteFixture(t)
			tc.change(&out, &worker)
			raw, err := json.Marshal(worker)
			if err != nil {
				t.Fatal(err)
			}
			out.WorkerFrame = append(raw, '\n')
			if raw, err := makeBlockWriteReceipt("batch", "boot", "input", "", out, 17, 21); err == nil || raw != nil {
				t.Fatalf("accepted invalid worker evidence: %v", err)
			}
		})
	}
	out, _ := blockWriteFixture(t)
	out.WorkerFrame = append([]byte(`{"inode":21,`), out.WorkerFrame[1:]...)
	if raw, err := makeBlockWriteReceipt("batch", "boot", "input", "", out, 17, 21); err == nil || raw != nil {
		t.Fatalf("accepted duplicate worker evidence fields: %v", err)
	}
}

func TestBlockWriteMountsRequireUniqueFixtureDevices(t *testing.T) {
	const work = "45 1 252:1 / /block-work rw,nosuid,nodev,noexec - ext4 /dev/vda1 rw\n"
	const records = "46 1 252:2 / /block-records rw,nosuid,nodev,noexec - ext4 /dev/vda2 rw\n"
	if err := checkBlockWriteMounts(work+records, "252:1", "252:2"); err != nil {
		t.Fatal(err)
	}
	for _, table := range []string{
		work,
		work + records + strings.ReplaceAll(records, "/block-records", "/alias"),
		strings.Replace(work, " / /block-work ", " /subdir /block-work ", 1) + records,
		work + strings.Replace(records, " rw,nosuid", " ro,nosuid", 1),
	} {
		if err := checkBlockWriteMounts(table, "252:1", "252:2"); err == nil {
			t.Fatal("accepted incomplete or aliased mounts")
		}
	}
}

func TestBlockWritePublicationPreservesPendingOnConflict(t *testing.T) {
	for _, conflict := range []bool{false, true} {
		dirPath := t.TempDir()
		dir, err := os.Open(dirPath)
		if err != nil {
			t.Fatal(err)
		}
		defer dir.Close()
		pendingPath := filepath.Join(dirPath, blockReceiptPending)
		finalPath := filepath.Join(dirPath, blockReceiptFinal)
		pending, err := os.OpenFile(pendingPath, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
		if err != nil {
			t.Fatal(err)
		}
		defer pending.Close()
		if conflict {
			if err := os.WriteFile(finalPath, []byte("original\n"), 0o600); err != nil {
				t.Fatal(err)
			}
		}
		var out blockWriteResult
		raw := []byte("{\"synthetic\":true}\n")
		// Exercise the recorder's ordering with temporary files. The Linux
		// loader supplies renameat2 for the exclusive operation on the guest.
		rename := func(fd uintptr) error {
			if fd != dir.Fd() || !out.FileSynced || out.DirectorySynced || out.Published != nil {
				t.Fatal("rename was called outside the publication sequence")
			}
			if got, err := os.ReadFile(pendingPath); err != nil || !bytes.Equal(got, raw) {
				t.Fatalf("rename received incomplete bytes: %v", err)
			}
			if conflict {
				return syscall.EEXIST
			}
			return os.Rename(pendingPath, finalPath)
		}
		err = publishBlockWrite(dir, pending, raw, &out, rename)
		if conflict {
			got, readErr := os.ReadFile(finalPath)
			staged, stageErr := os.ReadFile(pendingPath)
			if !errors.Is(err, syscall.EEXIST) || out.DirectorySynced || out.Published != nil ||
				readErr != nil || stageErr != nil || string(got) != "original\n" || !bytes.Equal(staged, raw) {
				t.Fatalf("conflict lost or replaced evidence: %v %v %v", err, readErr, stageErr)
			}
			continue
		}
		before, errBefore := pending.Stat()
		after, errAfter := os.Stat(finalPath)
		if err != nil || errBefore != nil || errAfter != nil || !os.SameFile(before, after) ||
			!out.DirectorySynced || !bytes.Equal(out.Published, raw) {
			t.Fatalf("publication lost its bytes or inode: %v %v %v", err, errBefore, errAfter)
		}
	}
}
