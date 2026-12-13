//go:build g0blocktiming && (linux || darwin)

package main

import (
	"context"
	"fmt"
	"io"
	"time"
)

const (
	timingInterval    = 1024
	timingRecordBytes = 53
	timingMaxMicros   = 99999999
)

type checkpointBlockWork struct {
	file      blockWorkFile
	writeTime time.Duration
	syncTime  time.Duration
	statTime  time.Duration
}

func (f *checkpointBlockWork) writeBlock(data []byte, offset int64) (int, error) {
	start := time.Now()
	n, err := f.file.writeBlock(data, offset)
	f.writeTime += time.Since(start)
	return n, err
}

func (f *checkpointBlockWork) sync() error {
	start := time.Now()
	err := f.file.sync()
	f.syncTime += time.Since(start)
	return err
}

func (f *checkpointBlockWork) allocation() (int64, int64, error) {
	start := time.Now()
	size, sectors, err := f.file.allocation()
	f.statTime += time.Since(start)
	return size, sectors, err
}

func observeTimedBlockWork(ctx context.Context, file blockWorkFile, started time.Time, output io.Writer) (blockWorkObservation, error) {
	probe := checkpointBlockWork{file: file}
	checkpoint := func(completed int) error {
		if completed%timingInterval != 0 {
			return nil
		}
		elapsed := time.Since(started).Microseconds()
		if elapsed < 0 || elapsed > timingMaxMicros {
			return fmt.Errorf("block timing elapsed counter outside the eight-digit range")
		}
		var record [timingRecordBytes]byte
		raw := fmt.Appendf(record[:0], "n=%06d w=%08d s=%08d a=%08d e=%08d\n",
			completed, probe.writeTime.Microseconds(), probe.syncTime.Microseconds(),
			probe.statTime.Microseconds(), elapsed)
		if len(raw) != len(record) {
			return fmt.Errorf("block timing record outside the fixed frame size")
		}
		n, err := output.Write(raw)
		if err != nil {
			return fmt.Errorf("emit block timing checkpoint: %w", err)
		}
		if n != len(raw) {
			return fmt.Errorf("emit block timing checkpoint: %w", io.ErrShortWrite)
		}
		return nil
	}
	if err := checkpoint(0); err != nil {
		return blockWorkObservation{}, err
	}
	return observeBlockWork(ctx, &probe, blockWorkerFormat, checkpoint)
}
