//go:build linux && arm64 && g0blockworker && g0blocktiming && !g0prepare && !g0read && !g0blockread && !g0blockwrite

package main

import (
	"context"
	"os"
	"time"
)

func observeWorkerBlocks(ctx context.Context, fd blockWorkFD, started time.Time) (blockWorkObservation, error) {
	return observeTimedBlockWork(ctx, fd, started, os.Stderr)
}
