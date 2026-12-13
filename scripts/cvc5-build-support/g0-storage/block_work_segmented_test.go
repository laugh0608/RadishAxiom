//go:build linux || darwin

package main

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"syscall"
	"testing"
	"time"
)

// The candidate can only drive the in-memory fixture. The clock charges a
// complete synthetic attempt, including a possible failure, before its result
// can be used. Neither the guest worker nor its v1 format selects this plan.
func simulateSegmentedWork(f *blockWorkFixture, prefixCost, tailCost time.Duration) (blockWorkObservation, error) {
	var obs blockWorkObservation
	var elapsed time.Duration
	var data [16 << 10]byte
	limit := int64(partitions[0].sectors) * sectorSize
	for offset := int64(0); offset < limit; {
		step, cost := blockWorkBytes, tailCost
		if offset < 48<<20 {
			step, cost = len(data), prefixCost
		}
		elapsed += cost
		if elapsed >= blockWorkerDuration {
			return obs, context.DeadlineExceeded
		}
		n, err := f.writeBlock(data[:step], offset)
		if err != nil || n != step {
			return recordBlockWorkFailure(obs, blockWorkFailure{
				Operation: "write", Offset: offset, Requested: step, ReturnValue: n, Written: max(n, 0),
			}, err)
		}
		if err := f.sync(); err != nil {
			return recordBlockWorkFailure(obs, blockWorkFailure{
				Operation: "fsync", Offset: offset, Requested: step, ReturnValue: -1, Written: n,
			}, err)
		}
		size, sectors, err := f.allocation()
		if err != nil {
			return obs, err
		}
		offset += int64(step)
		if size != offset || sectors < size/sectorSize || sectors < obs.AllocatedSectors {
			return obs, errors.New("inconsistent synthetic allocation")
		}
		obs.CompletedBlocks += step / blockWorkBytes
		obs.AllocatedSectors = sectors
	}
	return obs, errors.New("partition bound reached without failure")
}

func TestSegmentedWorkFirstFailure(t *testing.T) {
	const split = 48 << 20
	const lastLarge = split - (16 << 10)
	for _, tc := range []struct {
		name     string
		call     int
		write    bool
		result   int
		err      error
		want     blockWorkFailure
		eligible bool
	}{
		{"last large write", 3072, true, -1, syscall.ENOSPC,
			blockWorkFailure{"write", int(syscall.ENOSPC), -1, lastLarge, 16384, 0}, false},
		{"last large sync", 3072, false, -1, syscall.ENOSPC,
			blockWorkFailure{"fsync", int(syscall.ENOSPC), -1, lastLarge, 16384, 16384}, false},
		{"partial large write", 3072, true, 4096, nil,
			blockWorkFailure{"write", 0, 4096, lastLarge, 16384, 4096}, false},
		{"first small write", 3073, true, -1, syscall.ENOSPC,
			blockWorkFailure{"write", int(syscall.ENOSPC), -1, split, 4096, 0}, true},
		{"partial small write", 3073, true, 512, nil,
			blockWorkFailure{"write", 0, 512, split, 4096, 512}, false},
		{"interrupted", 3073, true, -1, syscall.EINTR,
			blockWorkFailure{"write", int(syscall.EINTR), -1, split, 4096, 0}, false},
		{"sync error", 3073, false, -1, syscall.EIO,
			blockWorkFailure{"fsync", int(syscall.EIO), -1, split, 4096, 4096}, false},
		{"tail sync", 5513, false, -1, syscall.ENOSPC,
			blockWorkFailure{"fsync", int(syscall.ENOSPC), -1, 14728 * 4096, 4096, 4096}, true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f := blockWorkFixture{failedCall: tc.call, writeFailure: tc.write, returnValue: tc.result, err: tc.err}
			obs, err := simulateSegmentedWork(&f, 0, 0)
			if err != nil || obs.FirstFailure == nil || *obs.FirstFailure != tc.want ||
				int64(obs.CompletedBlocks)*4096 != tc.want.Offset || obs.AllocatedSectors*512 != tc.want.Offset {
				t.Fatalf("observation = %+v, first failure = %+v, err = %v", obs, obs.FirstFailure, err)
			}
			syncs := tc.call
			if tc.write {
				syncs--
			}
			if len(f.offsets) != tc.call || f.syncCalls != syncs || f.allocationCalls != tc.call-1 ||
				f.written != tc.want.Offset+int64(tc.want.Written) {
				t.Fatalf("writes %d, syncs %d, checks %d, bytes %d", len(f.offsets), f.syncCalls, f.allocationCalls, f.written)
			}

			// Cross-check only the existing terminal conditions. v1 cannot
			// attest to the preceding request sizes or number of syncs.
			out, worker := blockWriteFixture(t)
			out.Work.Before.AvailableBlocks = uint64(obs.CompletedBlocks)
			worker.Observation = obs
			frame, err := json.Marshal(worker)
			if err != nil {
				t.Fatal(err)
			}
			out.WorkerFrame = append(frame, '\n')
			_, err = makeBlockWriteReceipt("synthetic", "11111111-1111-4111-8111-111111111111", strings.Repeat("a", 64), out, 17, 21)
			if (err == nil) != tc.eligible {
				t.Fatalf("unexpected terminal decision: %v", err)
			}
		})
	}
}

func TestSegmentedWorkBounds(t *testing.T) {
	f := blockWorkFixture{}
	obs, err := simulateSegmentedWork(&f, 0, 0)
	if err == nil || obs.FirstFailure != nil || obs.CompletedBlocks != 16384 || f.written != 64<<20 ||
		len(f.offsets) != 7168 || f.syncCalls != 7168 || f.allocationCalls != 7168 {
		t.Fatalf("partition bound: %+v, writes %d, err %v", obs, len(f.offsets), err)
	}
	for i, offset := range f.offsets {
		want := int64(min(i, 3072)*16384 + max(i-3072, 0)*4096)
		if offset != want {
			t.Fatalf("write %d at %d, want %d", i+1, offset, want)
		}
	}
	for _, call := range []int{1, 3072, 3073, 5513} {
		f = blockWorkFixture{unallocatedCall: call}
		obs, err = simulateSegmentedWork(&f, 0, 0)
		if err == nil || obs.FirstFailure != nil || len(f.offsets) != call || f.syncCalls != call ||
			f.allocationCalls != call || int64(obs.CompletedBlocks)*4096 != f.offsets[call-1] {
			t.Fatalf("unallocated step %d: %+v, err %v", call, obs, err)
		}
	}
}

func TestSegmentedWorkV1CannotDistinguishSchedules(t *testing.T) {
	flat := blockWorkFixture{failedCall: 14729, writeFailure: true, returnValue: -1, err: syscall.ENOSPC}
	segmented := flat
	segmented.failedCall = 5513
	a, errA := observeBlockWork(context.Background(), &flat, nil)
	b, errB := simulateSegmentedWork(&segmented, 0, 0)
	if errA != nil || errB != nil || a.FirstFailure == nil || flat.syncCalls != 14728 || segmented.syncCalls != 5512 ||
		!reflect.DeepEqual(a, b) {
		t.Fatalf("4 KiB: %+v (%v), segmented: %+v (%v)", a, errA, b, errB)
	}
}

func TestSegmentedWorkSyntheticDeadline(t *testing.T) {
	// 2026-12-05 last complete checkpoint. Only the 4 KiB mean was measured.
	tail := 59247709 * time.Microsecond / 7168
	for _, tc := range []struct {
		name    string
		prefix  time.Duration
		results int
	}{
		{"12 ms prefix", 12 * time.Millisecond, 5513},
		{"13 ms prefix", 13 * time.Millisecond, 3072 + 2427},
		{"exactly 60 s at split", 60 * time.Second / 3072, 3071},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f := blockWorkFixture{failedCall: 5513, writeFailure: true, returnValue: -1, err: syscall.ENOSPC}
			obs, err := simulateSegmentedWork(&f, tc.prefix, tail)
			if len(f.offsets) != tc.results {
				t.Fatalf("got %d results before the deadline, want %d", len(f.offsets), tc.results)
			}
			if tc.results < f.failedCall {
				if !errors.Is(err, context.DeadlineExceeded) || obs.FirstFailure != nil {
					t.Fatalf("accepted a late observation: %+v, err %v", obs, err)
				}
			} else if err != nil || obs.CompletedBlocks != 14728 || obs.FirstFailure == nil ||
				obs.FirstFailure.Errno != int(syscall.ENOSPC) {
				t.Fatalf("missing synthetic tail failure: %+v, err %v", obs, err)
			}
		})
	}
}
