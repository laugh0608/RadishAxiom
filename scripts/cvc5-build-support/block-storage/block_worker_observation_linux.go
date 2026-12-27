//go:build linux && arm64 && g0blockworker && !g0blocktiming && !g0prepare && !g0read && !g0blockread && !g0blockwrite

package main

import (
	"context"
	"time"
)

func observeWorkerBlocks(ctx context.Context, fd blockWorkFD, _ time.Time, format string) (blockWorkObservation, error) {
	return observeBlockWork(ctx, fd, format, nil)
}
