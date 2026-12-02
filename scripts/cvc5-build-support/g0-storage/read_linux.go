//go:build linux && arm64 && g0read && !g0prepare

package main

import (
	"context"
	"fmt"
	"os"
	"syscall"
)

const role = "read"
const expectedRO = 1

func observePartition(ctx context.Context, i int, o fsObservation) (mountedFS, error) {
	var observed mountedFS
	f, err := partitionDevice(ctx, i)
	if err != nil {
		return observed, err
	}
	defer f.Close()
	dev := "/dev/" + f.Name()
	flags := uintptr(syscall.MS_RDONLY | syscall.MS_NODEV | syscall.MS_NOSUID | syscall.MS_NOEXEC)
	if err := syscall.Mount(dev, "/inspect", "ext4", flags, "noload"); err != nil {
		return observed, err
	}
	var fs syscall.Statfs_t
	err = syscall.Statfs("/inspect", &fs)
	unmountErr := syscall.Unmount("/inspect", 0)
	if err != nil {
		return observed, err
	}
	if unmountErr != nil {
		return observed, unmountErr
	}
	if fs.Type != 0xef53 || fs.Flags&1 == 0 || fs.Bsize != 4096 || fs.Frsize != 4096 || fs.Blocks > uint64(o.Blocks) ||
		fs.Bavail > fs.Bfree || fs.Bfree > fs.Blocks || fs.Files != uint64(o.Inodes) || fs.Ffree > fs.Files || fs.Ffree == 0 {
		return observed, fmt.Errorf("%s: inconsistent read-only ext4 statfs", o.Label)
	}
	if i == 1 && fs.Bavail < 32768 {
		return observed, fmt.Errorf("record volume below 128 MiB: %d blocks available", fs.Bavail)
	}
	return mountedFS{o, fs.Bavail, fs.Ffree, true}, nil
}

func operate(ctx context.Context, disk *os.File) (any, error) {
	if err := checkGPT(disk); err != nil {
		return nil, err
	}
	for _, name := range []string{"crc16", "mbcache", "jbd2", "ext4"} {
		if err := loadModule(name); err != nil {
			return nil, err
		}
	}
	var result []mountedFS
	for i, p := range partitions {
		o, err := readSuper(disk, p)
		if err != nil {
			return nil, err
		}
		row, err := observePartition(ctx, i, o)
		if err != nil {
			return nil, err
		}
		result = append(result, row)
	}
	return result, nil
}
