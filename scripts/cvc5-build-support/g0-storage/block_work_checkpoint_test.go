//go:build g0blocktiming && (linux || darwin)

package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
	"syscall"
	"testing"
	"time"
)

func TestBlockTimingEmitsBoundedCheckpoints(t *testing.T) {
	var out bytes.Buffer
	fixture := blockWorkFixture{}
	result, err := observeTimedBlockWork(context.Background(), &fixture, time.Now(), &out)
	if err == nil || result.FirstFailure != nil || result.CompletedBlocks != 16384 {
		t.Fatalf("unexpected stopping point: %+v, %v", result, err)
	}
	lines := strings.Split(out.String(), "\n")
	if len(lines) != 18 || lines[17] != "" || out.Len() != 901 {
		t.Fatalf("timing frame size = %d bytes in %d lines", out.Len(), len(lines))
	}
	for index, line := range lines[:17] {
		if len(line) != timingRecordBytes-1 || !strings.HasPrefix(line, fmt.Sprintf("n=%06d ", index*1024)) {
			t.Fatalf("bad timing checkpoint %d: %q", index, line)
		}
	}
}

func TestBlockTimingLeavesFirstIncompleteStepUncounted(t *testing.T) {
	var out bytes.Buffer
	fixture := blockWorkFixture{failedCall: timingInterval, err: syscall.ENOSPC}
	result, err := observeTimedBlockWork(context.Background(), &fixture, time.Now(), &out)
	if err != nil || result.CompletedBlocks != timingInterval-1 || result.FirstFailure == nil ||
		result.FirstFailure.Operation != "fsync" || result.FirstFailure.Errno != int(syscall.ENOSPC) ||
		result.FirstFailure.Offset != int64(timingInterval-1)*blockWorkBytes {
		t.Fatalf("first incomplete operation changed: %+v, %v", result, err)
	}
	if out.Len() != timingRecordBytes {
		t.Fatalf("checkpoint published for an incomplete interval: %q", out.String())
	}
}

type shortTimingOutput struct{}

func (shortTimingOutput) Write(data []byte) (int, error) {
	return len(data) - 1, nil
}

func TestBlockTimingStopsBeforeWritingWithIncompleteHeader(t *testing.T) {
	fixture := blockWorkFixture{}
	result, err := observeTimedBlockWork(context.Background(), &fixture, time.Now(), shortTimingOutput{})
	if !errors.Is(err, io.ErrShortWrite) || result.CompletedBlocks != 0 || len(fixture.offsets) != 0 {
		t.Fatalf("writer ran without the initial checkpoint: %+v, %v", result, err)
	}
}

type timingPipeProbe struct {
	io.Writer
	received int
	after    func()
}

func (p *timingPipeProbe) Write(raw []byte) (int, error) {
	n, err := p.Writer.Write(raw)
	p.received += n
	if p.received >= 2*timingRecordBytes && p.after != nil {
		after := p.after
		p.after = nil
		after()
	}
	return n, err
}

func TestBlockTimingCaptureSurvivesProcessCancellation(t *testing.T) {
	const childEnv = "RAXC_G0_TIMING_TEST_CHILD"
	if os.Getenv(childEnv) == "1" {
		output := timingPipeProbe{Writer: os.Stderr, after: func() { time.Sleep(10 * time.Second) }}
		fixture := blockWorkFixture{}
		_, _ = observeTimedBlockWork(context.Background(), &fixture, time.Now(), &output)
		os.Exit(1)
	}

	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	var capture bytes.Buffer
	cmd := exec.CommandContext(ctx, os.Args[0], "-test.run=^TestBlockTimingCaptureSurvivesProcessCancellation$")
	cmd.Env = append(os.Environ(), childEnv+"=1")
	cmd.Stderr = &timingPipeProbe{Writer: &capture, after: cancel}
	err := cmd.Run()
	var exit *exec.ExitError
	if !errors.Is(ctx.Err(), context.Canceled) || !errors.As(err, &exit) || exit.ExitCode() != -1 {
		t.Fatalf("child did not stop at cancellation: %v, %v", ctx.Err(), err)
	}
	if capture.Len() != 2*timingRecordBytes || !strings.HasPrefix(capture.String()[timingRecordBytes:], "n=001024 ") {
		t.Fatalf("checkpoints lost on child termination: %q", capture.String())
	}
}
