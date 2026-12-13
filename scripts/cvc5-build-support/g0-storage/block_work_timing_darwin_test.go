//go:build darwin && arm64 && g0worktimingreview

package main

import (
	"bytes"
	"context"
	"errors"
	"os"
	"syscall"
	"testing"
	"time"
)

const timingReviewSteps = 1024

type operationTiming struct {
	calls int
	total time.Duration
	max   time.Duration
}

func (m *operationTiming) observe(start time.Time) {
	elapsed := time.Since(start)
	m.calls++
	m.total += elapsed
	m.max = max(m.max, elapsed)
}

type timedBlockWork struct {
	fd        blockWorkFD
	fullSync  bool
	stop      context.CancelFunc
	writeTime operationTiming
	syncTime  operationTiming
	statTime  operationTiming
}

func (f *timedBlockWork) writeBlock(data []byte, offset int64) (int, error) {
	start := time.Now()
	n, err := f.fd.writeBlock(data, offset)
	f.writeTime.observe(start)
	return n, err
}

func (f *timedBlockWork) sync() error {
	start := time.Now()
	var err error
	if f.fullSync {
		_, _, errno := syscall.Syscall(syscall.SYS_FCNTL, uintptr(f.fd), syscall.F_FULLFSYNC, 0)
		if errno != 0 {
			err = errno
		}
	} else {
		err = f.fd.sync()
	}
	f.syncTime.observe(start)
	return err
}

func (f *timedBlockWork) allocation() (int64, int64, error) {
	start := time.Now()
	size, sectors, err := f.fd.allocation()
	f.statTime.observe(start)
	if f.statTime.calls == timingReviewSteps {
		f.stop()
	}
	return size, sectors, err
}

// The optional review times the three operations of the existing write loop
// against ordinary files on the host volume.
func TestBlockWorkTimingReview(t *testing.T) {
	dir := t.TempDir()
	modes := []struct {
		name string
		full bool
	}{{"fsync", false}, {"fullfsync", true}}
	for round := range 3 {
		for index := range modes {
			mode := modes[(index+round)%len(modes)]
			file, err := os.CreateTemp(dir, mode.name+"-")
			if err != nil {
				t.Fatal(err)
			}
			ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
			probe := timedBlockWork{fd: blockWorkFD(file.Fd()), fullSync: mode.full, stop: cancel}
			start := time.Now()
			observed, runErr := observeBlockWork(ctx, &probe, blockWorkerFormat, nil)
			elapsed := time.Since(start)
			cancel()
			if err := file.Close(); err != nil {
				t.Fatal(err)
			}
			if !errors.Is(runErr, context.Canceled) || observed.FirstFailure != nil ||
				observed.CompletedBlocks != timingReviewSteps || probe.writeTime.calls != timingReviewSteps ||
				probe.syncTime.calls != timingReviewSteps || probe.statTime.calls != timingReviewSteps {
				t.Fatalf("%s round %d: observation %+v, error %v", mode.name, round+1, observed, runErr)
			}
			raw, err := os.ReadFile(file.Name())
			if err != nil || len(raw) != timingReviewSteps*blockWorkBytes || bytes.Count(raw, []byte{0xa5}) != len(raw) {
				t.Fatalf("%s round %d: unexpected contents, error %v", mode.name, round+1, err)
			}
			t.Logf("mode=%s round=%d steps=%d elapsed_ns=%d pwrite_ns=%d sync_ns=%d fstat_ns=%d max_pwrite_ns=%d max_sync_ns=%d max_fstat_ns=%d",
				mode.name, round+1, observed.CompletedBlocks, elapsed.Nanoseconds(), probe.writeTime.total.Nanoseconds(),
				probe.syncTime.total.Nanoseconds(), probe.statTime.total.Nanoseconds(), probe.writeTime.max.Nanoseconds(),
				probe.syncTime.max.Nanoseconds(), probe.statTime.max.Nanoseconds())
		}
	}
}
