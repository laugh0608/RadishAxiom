//go:build linux && arm64 && g0blockworker && !g0prepare && !g0read && !g0blockread

package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strconv"
	"syscall"
	"time"
)

const (
	blockWorkerID       = 1000
	blockWorkerFD       = 3
	blockWorkerDuration = 60 * time.Second
)

type blockWorkerReport struct {
	Format      string               `json:"format"`
	Device      uint64               `json:"device"`
	Inode       uint64               `json:"inode"`
	Observation blockWorkObservation `json:"observation"`
	Error       string               `json:"error,omitempty"`
}

func validateBlockWorker(args []string, fd int) (syscall.Stat_t, error) {
	var st syscall.Stat_t
	if len(args) != 2 || os.Getppid() != 1 || os.Getuid() != blockWorkerID || os.Geteuid() != blockWorkerID ||
		os.Getgid() != blockWorkerID || os.Getegid() != blockWorkerID {
		return st, fmt.Errorf("requires a fixed non-root child of PID 1 with a pinned work descriptor")
	}
	groups, err := os.Getgroups()
	if err != nil {
		return st, fmt.Errorf("inspect supplementary groups: %w", err)
	}
	if len(groups) != 0 {
		return st, fmt.Errorf("worker inherited supplementary groups")
	}
	status, err := os.Open("/proc/self/status")
	if err != nil {
		return st, fmt.Errorf("open worker privilege status: %w", err)
	}
	var proc syscall.Statfs_t
	statErr := syscall.Fstatfs(int(status.Fd()), &proc)
	if statErr != nil || proc.Type != 0x9fa0 || proc.Flags&1 == 0 {
		return st, errors.Join(fmt.Errorf("worker status requires read-only procfs"), statErr, status.Close())
	}
	privilegeErr := checkBlockWorkerPrivileges(status)
	if err := errors.Join(privilegeErr, status.Close()); err != nil {
		return st, err
	}
	if err := syscall.Fstat(fd, &st); err != nil {
		return st, fmt.Errorf("inspect inherited work file: %w", err)
	}
	if st.Dev == 0 || st.Ino == 0 || args[0] != strconv.FormatUint(st.Dev, 10) || args[1] != strconv.FormatUint(st.Ino, 10) ||
		st.Mode != syscall.S_IFREG|0o600 || st.Uid != 0 || st.Gid != 0 || st.Nlink != 1 || st.Size != 0 || st.Blocks != 0 {
		return st, fmt.Errorf("wrong work file identity, mode or initial allocation")
	}
	flags, _, errno := syscall.Syscall(syscall.SYS_FCNTL, uintptr(fd), syscall.F_GETFL, 0)
	if errno != 0 {
		return st, fmt.Errorf("inspect inherited work descriptor flags: %w", errno)
	}
	if flags&syscall.O_ACCMODE != syscall.O_WRONLY || flags&(syscall.O_APPEND|syscall.O_DIRECT) != 0 {
		return st, fmt.Errorf("work descriptor requires ordinary positioned writes")
	}
	var fs syscall.Statfs_t
	if err := syscall.Fstatfs(fd, &fs); err != nil {
		return st, fmt.Errorf("inspect work filesystem: %w", err)
	}
	work := partitions[0]
	if fs.Type != 0xef53 || fs.Flags&1 != 0 || fs.Bsize != blockWorkBytes || fs.Frsize != blockWorkBytes ||
		fs.Blocks > uint64(work.sectors)*sectorSize/blockWorkBytes || fs.Bavail == 0 || fs.Bavail > fs.Bfree ||
		fs.Bfree > fs.Blocks || fs.Files != uint64(work.inodes) || fs.Ffree == 0 || fs.Ffree > fs.Files {
		return st, fmt.Errorf("inconsistent writable work ext4 geometry or free counts")
	}
	return st, nil
}

func runBlockWorker() int {
	for _, fd := range []int{int(os.Stdout.Fd()), int(os.Stderr.Fd())} {
		var st syscall.Stat_t
		if err := syscall.Fstat(fd, &st); err != nil || st.Mode&syscall.S_IFMT != syscall.S_IFIFO {
			return 1
		}
	}
	id, err := validateBlockWorker(os.Args[1:], blockWorkerFD)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	ctx, cancel := context.WithTimeout(context.Background(), blockWorkerDuration)
	observation, workErr := observeBlockWork(ctx, blockWorkFD(blockWorkerFD))
	cancel()
	report := blockWorkerReport{
		Format:      "radishaxiom-private-g0-block-worker-v1",
		Device:      id.Dev,
		Inode:       id.Ino,
		Observation: observation,
	}
	if err := errors.Join(workErr, syscall.Close(blockWorkerFD)); err != nil {
		report.Error = err.Error()
	}
	if err := json.NewEncoder(os.Stdout).Encode(report); err != nil {
		fmt.Fprintf(os.Stderr, "report work observation: %v\n", err)
		return 1
	}
	if report.Error != "" || observation.FirstFailure == nil {
		return 1
	}
	return 2
}

func main() {
	os.Exit(runBlockWorker())
}
