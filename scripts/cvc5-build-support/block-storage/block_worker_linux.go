//go:build linux && arm64 && g0blockworker && !g0prepare && !g0read && !g0blockread && !g0blockwrite

package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"syscall"
	"time"
)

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

func checkBlockWorkerDescriptors() error {
	var stdin syscall.Stat_t
	if err := syscall.Fstat(0, &stdin); err != nil || stdin.Mode&syscall.S_IFMT != syscall.S_IFCHR || stdin.Rdev != 0x103 {
		return fmt.Errorf("worker stdin must be the guest null device")
	}
	entries, err := os.ReadDir("/proc/self/fd")
	if err != nil {
		return err
	}
	for _, entry := range entries {
		fd, err := strconv.Atoi(entry.Name())
		if err != nil {
			return fmt.Errorf("invalid worker descriptor name")
		}
		if fd <= blockWorkerFD {
			continue
		}
		target, err := os.Readlink(filepath.Join("/proc/self/fd", entry.Name()))
		// ReadDir closes its own directory descriptor before returning the names.
		if errors.Is(err, os.ErrNotExist) {
			continue
		}
		if err != nil || (target != "anon_inode:[eventpoll]" && target != "anon_inode:[eventfd]") {
			return fmt.Errorf("unexpected inherited worker descriptor %d", fd)
		}
	}
	return nil
}

func probeBlockWorkerAccess() (int, error) {
	if err := checkBlockWorkerDescriptors(); err != nil {
		return 0, err
	}
	control := filepath.Join(blockRecordsMount, blockReceiptDir, blockReceiptPending)
	var denied syscall.Errno
	for _, path := range []string{control, "/dev/vda", "/dev/vda1", "/dev/vda2"} {
		fd, err := syscall.Open(path, syscall.O_WRONLY|syscall.O_NOFOLLOW|syscall.O_CLOEXEC|syscall.O_NONBLOCK, 0)
		if err == nil {
			syscall.Close(fd)
		}
		var errno syscall.Errno
		if !errors.As(err, &errno) || !blockPermissionDenied(int(errno)) {
			return 0, fmt.Errorf("expected permission denial opening %s for write, got %v", path, err)
		}
		if path == control {
			denied = errno
		}
	}
	flags := uintptr(syscall.MS_REMOUNT | syscall.MS_NODEV | syscall.MS_NOSUID | syscall.MS_NOEXEC | syscall.MS_NOATIME)
	if err := syscall.Mount("", blockRecordsMount, "", flags, ""); !errors.Is(err, syscall.EPERM) {
		return 0, fmt.Errorf("expected remount permission denial, got %v", err)
	}
	return int(denied), nil
}

// Only the segmented build pins its batch. Never read a plan from argv or
// the environment of the restricted worker.
var blockWorkerBatch string

func runBlockWorker() int {
	started := time.Now()
	format := blockWorkerFormat
	if blockWorkerBatch != "" {
		if blockWorkerBatch != segmentedBlockBatch {
			return 1
		}
		format = segmentedWorkerFormat
	}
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
	recordsErrno, err := probeBlockWorkerAccess()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	ctx, cancel := context.WithTimeout(context.Background(), blockWorkerDuration)
	observation, workErr := observeWorkerBlocks(ctx, blockWorkFD(blockWorkerFD), started, format)
	cancel()
	report := blockWorkerReport{
		Format: format, Batch: blockWorkerBatch, Device: id.Dev, Inode: id.Ino, Observation: observation,
		RecordsWriteErrno: recordsErrno, RecordsWriteFDAbsent: true, BlockDeviceDenied: true, RemountDenied: true,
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
