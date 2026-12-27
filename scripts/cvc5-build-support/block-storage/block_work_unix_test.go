//go:build linux || darwin

package main

import (
	"bytes"
	"context"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"syscall"
	"testing"
	"testing/synctest"
	"time"
)

type blockWorkFixture struct {
	offsets         []int64
	written         int64
	syncCalls       int
	allocationCalls int
	failedCall      int
	writeFailure    bool
	returnValue     int
	err             error
	unallocatedCall int
	afterOperation  func(string)
}

func (f *blockWorkFixture) writeBlock(data []byte, offset int64) (int, error) {
	if f.afterOperation != nil {
		defer f.afterOperation("write")
	}
	f.offsets = append(f.offsets, offset)
	if f.writeFailure && f.failedCall == len(f.offsets) {
		f.written += int64(max(f.returnValue, 0))
		return f.returnValue, f.err
	}
	f.written += int64(len(data))
	return len(data), nil
}

func (f *blockWorkFixture) sync() error {
	if f.afterOperation != nil {
		defer f.afterOperation("fsync")
	}
	f.syncCalls++
	if !f.writeFailure && f.failedCall == f.syncCalls {
		return f.err
	}
	return nil
}

func (f *blockWorkFixture) allocation() (int64, int64, error) {
	if f.afterOperation != nil {
		defer f.afterOperation("fstat")
	}
	f.allocationCalls++
	size := f.written
	if f.allocationCalls == f.unallocatedCall {
		return size, 0, nil
	}
	return size, size / sectorSize, nil
}

func TestBlockWorkPreservesFirstIncompleteOperation(t *testing.T) {
	for _, tc := range []struct {
		name      string
		fixture   blockWorkFixture
		failure   blockWorkFailure
		syncCalls int
	}{
		{"write ENOSPC", blockWorkFixture{failedCall: 2, writeFailure: true, returnValue: -1, err: syscall.ENOSPC},
			blockWorkFailure{"write", int(syscall.ENOSPC), -1, 4096, 4096, 0}, 1},
		{"fsync ENOSPC", blockWorkFixture{failedCall: 2, err: syscall.ENOSPC},
			blockWorkFailure{"fsync", int(syscall.ENOSPC), -1, 4096, 4096, 4096}, 2},
		{"positive short write", blockWorkFixture{failedCall: 2, writeFailure: true, returnValue: 1000},
			blockWorkFailure{"write", 0, 1000, 4096, 4096, 1000}, 1},
		{"interrupted write", blockWorkFixture{failedCall: 2, writeFailure: true, returnValue: -1, err: syscall.EINTR},
			blockWorkFailure{"write", int(syscall.EINTR), -1, 4096, 4096, 0}, 1},
		{"fsync I/O error", blockWorkFixture{failedCall: 2, err: syscall.EIO},
			blockWorkFailure{"fsync", int(syscall.EIO), -1, 4096, 4096, 4096}, 2},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f := tc.fixture
			got, err := observeBlockWork(context.Background(), &f, blockWorkerFormat, nil)
			want := blockWorkObservation{CompletedBlocks: 1, AllocatedSectors: 8, FirstFailure: &tc.failure}
			if err != nil || !reflect.DeepEqual(got, want) {
				t.Fatalf("observation = %+v, first failure = %+v, err = %v", got, got.FirstFailure, err)
			}
			if !reflect.DeepEqual(f.offsets, []int64{0, 4096}) || f.syncCalls != tc.syncCalls || f.allocationCalls != 1 {
				t.Fatalf("unexpected operations: offsets %v, syncs %d, allocation checks %d", f.offsets, f.syncCalls, f.allocationCalls)
			}
		})
	}
}

func TestBlockWorkRefusesUnallocatedProgress(t *testing.T) {
	f := blockWorkFixture{unallocatedCall: 1}
	obs, err := observeBlockWork(context.Background(), &f, blockWorkerFormat, nil)
	if err == nil || !strings.Contains(err.Error(), "inconsistent allocation") || obs.FirstFailure != nil || len(f.offsets) != 1 {
		t.Fatalf("unexpected unallocated progress: %+v, %v", obs, err)
	}
}

func TestBlockWorkStopsAtPartitionAndDeadlineBounds(t *testing.T) {
	f := blockWorkFixture{}
	obs, err := observeBlockWork(context.Background(), &f, blockWorkerFormat, nil)
	if err == nil || !strings.Contains(err.Error(), "write bound reached") || obs.FirstFailure != nil ||
		obs.CompletedBlocks != 16384 || len(f.offsets) != 16384 || f.offsets[16383] != 64*1024*1024-4096 {
		t.Fatalf("unexpected partition limit: %+v, %v", obs, err)
	}
	ctx, cancel := context.WithDeadline(context.Background(), time.Unix(0, 0))
	defer cancel()
	f = blockWorkFixture{}
	obs, err = observeBlockWork(ctx, &f, blockWorkerFormat, nil)
	if !errors.Is(err, context.DeadlineExceeded) || obs != (blockWorkObservation{}) || len(f.offsets) != 0 {
		t.Fatalf("unexpected expired deadline: %+v, %v", obs, err)
	}
}

func TestBlockWorkStopsDuringOperation(t *testing.T) {
	for _, tc := range []struct {
		name, operation string
		failure         bool
		syncs, stats    int
	}{
		{"written", "write", false, 0, 0},
		{"synced", "fsync", false, 1, 0},
		{"inspected", "fstat", false, 1, 1},
		{"write ENOSPC", "write", true, 0, 0},
		{"fsync ENOSPC", "fsync", true, 1, 0},
	} {
		t.Run(tc.name, func(t *testing.T) {
			ctx, cancel := context.WithCancel(context.Background())
			defer cancel()
			const prefix = blockPrefixBytes / blockPrefixStep
			f := blockWorkFixture{}
			if tc.failure {
				f.failedCall, f.writeFailure, f.returnValue, f.err = prefix+1, tc.operation == "write", -1, syscall.ENOSPC
			}
			f.afterOperation = func(op string) {
				if len(f.offsets) == prefix+1 && op == tc.operation {
					cancel()
				}
			}
			obs, err := observeBlockWork(ctx, &f, segmentedWorkerFormat, nil)
			if !errors.Is(err, context.Canceled) || len(f.offsets) != prefix+1 ||
				f.syncCalls != prefix+tc.syncs || f.allocationCalls != prefix+tc.stats ||
				obs.CompletedBlocks != blockPrefixBytes/blockWorkBytes || obs.Steps == nil ||
				*obs.Steps != (blockStepCounts{prefix, 0}) {
				t.Fatalf("unexpected progress after %s: %+v, syncs %d, stats %d, err %v", tc.operation, obs, f.syncCalls, f.allocationCalls, err)
			}
			fail := obs.FirstFailure
			if (fail != nil) != tc.failure || fail != nil && (fail.Operation != tc.operation ||
				fail.Errno != int(syscall.ENOSPC) || fail.Offset != blockPrefixBytes) {
				t.Fatalf("unexpected first failure: %+v", fail)
			}
		})
	}
}

// Model a deadline that has not yet delivered its cancellation notification.
type pendingBlockTimer struct {
	context.Context
	end time.Time
}

func (c pendingBlockTimer) Deadline() (time.Time, bool) { return c.end, true }

func TestBlockWorkDeadlineOnFirstFailure(t *testing.T) {
	// Module-off builds default to legacy timer channels. Only the virtual
	// clock in this test requires synchronous channels.
	t.Setenv("GODEBUG", os.Getenv("GODEBUG")+",asynctimerchan=0")
	synctest.Test(t, func(t *testing.T) {
		for _, op := range []string{"write", "fsync"} {
			for _, delta := range []time.Duration{-1, 0, 1} {
				ctx := pendingBlockTimer{context.Background(), time.Now().Add(blockWorkerDuration)}
				f := blockWorkFixture{
					failedCall: blockPrefixBytes/blockPrefixStep + 1, writeFailure: op == "write", returnValue: -1, err: syscall.ENOSPC,
				}
				f.afterOperation = func(name string) {
					if name == op && len(f.offsets) == f.failedCall {
						time.Sleep(blockWorkerDuration + delta)
					}
				}
				obs, err := observeBlockWork(ctx, &f, segmentedWorkerFormat, nil)
				if delta < 0 && err != nil || delta >= 0 && !errors.Is(err, context.DeadlineExceeded) {
					t.Errorf("%s at deadline %+d ns: %v", op, delta, err)
				}
				fail := obs.FirstFailure
				if fail == nil || fail.Operation != op || fail.Errno != int(syscall.ENOSPC) ||
					fail.Offset != blockPrefixBytes || obs.Steps == nil || obs.Steps.Tail != 0 {
					t.Fatalf("%s at deadline %+d ns lost its incomplete step: %+v", op, delta, obs)
				}
			}
		}
	})
}

func TestBlockWorkDescriptorUsesPositionedWrite(t *testing.T) {
	file, err := os.OpenFile(filepath.Join(t.TempDir(), "synthetic-block"), os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	fd := blockWorkFD(file.Fd())
	data := bytes.Repeat([]byte{0xa5}, 4096)
	if n, err := fd.writeBlock(data, 0); n != len(data) || err != nil {
		t.Fatalf("write = %d, %v", n, err)
	}
	if err := fd.sync(); err != nil {
		t.Fatal(err)
	}
	if size, sectors, err := fd.allocation(); size != 4096 || sectors < 8 || err != nil {
		t.Fatalf("allocation = %d, %d, %v", size, sectors, err)
	}
	if raw, err := os.ReadFile(file.Name()); err != nil || !bytes.Equal(raw, data) {
		t.Fatalf("temporary file readback differs: %v", err)
	}
}

func TestBlockWorkerPrivilegeStatusFailsClosed(t *testing.T) {
	const noCaps = "CapInh:\t0000000000000000\nCapPrm:\t0000000000000000\nCapEff:\t0000000000000000\nCapAmb:\t0000000000000000\n"
	allowed := noCaps + "NoNewPrivs:\t1\n"
	if err := checkBlockWorkerPrivileges(strings.NewReader(allowed)); err != nil {
		t.Fatal(err)
	}
	for _, input := range []string{
		noCaps,
		noCaps + "NoNewPrivs:\t0\n",
		strings.Replace(allowed, "CapEff:\t0000000000000000", "CapEff:\t0000000000000001", 1),
		allowed + strings.Repeat("X\n", storageFrameLimit),
	} {
		if err := checkBlockWorkerPrivileges(strings.NewReader(input)); err == nil {
			t.Fatal("accepted missing, privileged or oversized process status")
		}
	}
}
