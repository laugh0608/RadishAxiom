//go:build linux && arm64 && g0blockworker && g0blocktiming && !g0prepare && !g0read && !g0blockread && !g0blockwrite

package main

import (
	"context"
	"fmt"
	"os"
	"time"
)

func observeWorkerBlocks(ctx context.Context, fd blockWorkFD, started time.Time, format string) (blockWorkObservation, error) {
	if format != blockWorkerFormat {
		return blockWorkObservation{}, fmt.Errorf("timing worker requires the original 4 KiB schedule")
	}
	return observeTimedBlockWork(ctx, fd, started, os.Stderr)
}
