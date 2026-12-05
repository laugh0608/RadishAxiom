//go:build linux || darwin

package main

import (
	"bufio"
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"strings"
	"syscall"
)

const blockWorkBytes = 4096

type blockWorkFailure struct {
	Operation   string `json:"operation"`
	Errno       int    `json:"errno"`
	ReturnValue int    `json:"return_value"`
	Offset      int64  `json:"offset"`
	Requested   int    `json:"requested"`
	Written     int    `json:"written"`
}

type blockWorkObservation struct {
	CompletedBlocks  int               `json:"completed_blocks"`
	AllocatedSectors int64             `json:"allocated_sectors"`
	FirstFailure     *blockWorkFailure `json:"first_failure,omitempty"`
}

type blockWorkFile interface {
	writeBlock([]byte, int64) (int, error)
	sync() error
	allocation() (size int64, sectors int64, err error)
}

type blockWorkFD int

func (fd blockWorkFD) writeBlock(data []byte, offset int64) (int, error) {
	// WriteAt can retry a short write. Preserve the first syscall result.
	return syscall.Pwrite(int(fd), data, offset)
}

func (fd blockWorkFD) sync() error {
	return syscall.Fsync(int(fd))
}

func (fd blockWorkFD) allocation() (int64, int64, error) {
	var st syscall.Stat_t
	err := syscall.Fstat(int(fd), &st)
	return st.Size, st.Blocks, err
}

func observeBlockWork(ctx context.Context, file blockWorkFile, completed func(int) error) (blockWorkObservation, error) {
	var observed blockWorkObservation
	data := bytes.Repeat([]byte{0xa5}, blockWorkBytes)
	limit := int64(partitions[0].sectors) * sectorSize
	for offset := int64(0); offset < limit; offset += blockWorkBytes {
		if err := ctx.Err(); err != nil {
			return observed, fmt.Errorf("before block at offset %d: %w", offset, err)
		}
		n, err := file.writeBlock(data, offset)
		if err != nil || n != len(data) {
			failure := blockWorkFailure{
				Operation: "write", ReturnValue: n, Offset: offset, Requested: len(data), Written: max(n, 0),
			}
			return recordBlockWorkFailure(observed, failure, err)
		}
		if err := file.sync(); err != nil {
			failure := blockWorkFailure{
				Operation: "fsync", ReturnValue: -1, Offset: offset, Requested: len(data), Written: n,
			}
			return recordBlockWorkFailure(observed, failure, err)
		}
		size, sectors, err := file.allocation()
		if err != nil {
			return observed, fmt.Errorf("inspect allocation at offset %d: %w", offset, err)
		}
		if size != offset+blockWorkBytes || sectors < size/sectorSize || sectors < observed.AllocatedSectors {
			return observed, fmt.Errorf("inconsistent allocation at offset %d: size %d, sectors %d", offset, size, sectors)
		}
		observed.CompletedBlocks++
		observed.AllocatedSectors = sectors
		if completed != nil {
			if err := completed(observed.CompletedBlocks); err != nil {
				return observed, err
			}
		}
	}
	return observed, fmt.Errorf("work partition write bound reached without a failed allocation operation")
}

func recordBlockWorkFailure(observed blockWorkObservation, failure blockWorkFailure, err error) (blockWorkObservation, error) {
	var errno syscall.Errno
	if err != nil && !errors.As(err, &errno) {
		return observed, fmt.Errorf("%s at offset %d returned %d without a syscall errno: %w",
			failure.Operation, failure.Offset, failure.ReturnValue, err)
	}
	failure.Errno = int(errno)
	observed.FirstFailure = &failure
	return observed, nil
}

func checkBlockWorkerPrivileges(status io.Reader) error {
	want := map[string]string{
		"CapInh": "0000000000000000", "CapPrm": "0000000000000000",
		"CapEff": "0000000000000000", "CapAmb": "0000000000000000", "NoNewPrivs": "1",
	}
	bounded := &io.LimitedReader{R: status, N: storageFrameLimit + 1}
	scanner := bufio.NewScanner(bounded)
	for scanner.Scan() {
		key, value, found := strings.Cut(scanner.Text(), ":")
		if expected, required := want[key]; found && required {
			if strings.TrimSpace(value) != expected {
				return fmt.Errorf("worker privilege check failed for %s", key)
			}
			delete(want, key)
		}
	}
	if err := scanner.Err(); err != nil {
		return fmt.Errorf("read worker privilege status: %w", err)
	}
	if bounded.N == 0 {
		return fmt.Errorf("oversized worker privilege status")
	}
	if len(want) > 0 {
		return fmt.Errorf("incomplete worker privilege status")
	}
	return nil
}
