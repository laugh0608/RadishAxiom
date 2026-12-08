//go:build linux && arm64 && (g0read || g0blockread) && !g0prepare && !g0blockwrite

package main

import (
	"context"
	"fmt"
	"os"
	"syscall"
)

const expectedRO = 1

func observePartition(ctx context.Context, i int, o fsObservation, result *blockReadResult) error {
	f, err := partitionDevice(ctx, i)
	if err != nil {
		return err
	}
	defer f.Close()
	var device syscall.Stat_t
	if blockRead && o.Label == "records" {
		if err := syscall.Fstat(int(f.Fd()), &device); err != nil {
			return err
		}
	}
	dev := "/dev/" + f.Name()
	flags := uintptr(syscall.MS_RDONLY | syscall.MS_NODEV | syscall.MS_NOSUID | syscall.MS_NOEXEC)
	const mount = "/inspect"
	if err := syscall.Mount(dev, mount, "ext4", flags, "noload"); err != nil {
		return err
	}
	err = inspectMount(mount, uint64(device.Rdev), o, result)
	unmountErr := syscall.Unmount(mount, 0)
	if err != nil {
		return err
	}
	return unmountErr
}

func inspectMount(mount string, device uint64, o fsObservation, result *blockReadResult) error {
	var fs syscall.Statfs_t
	if err := syscall.Statfs(mount, &fs); err != nil {
		return err
	}
	if fs.Type != 0xef53 || fs.Flags&1 == 0 || fs.Bsize != 4096 || fs.Frsize != 4096 || fs.Blocks > uint64(o.Blocks) ||
		fs.Bavail > fs.Bfree || fs.Bfree > fs.Blocks || fs.Files != uint64(o.Inodes) || fs.Ffree > fs.Files || fs.Ffree == 0 {
		return fmt.Errorf("%s: inconsistent read-only ext4 statfs", o.Label)
	}
	if o.Label == "records" {
		if fs.Bavail < 32768 {
			return fmt.Errorf("record volume below 128 MiB: %d blocks available", fs.Bavail)
		}
		if blockRead {
			capture, err := captureBlockReceipt(mount, device, 0, 0, o.UUID)
			if err != nil {
				return err
			}
			result.Receipt = capture
		}
	}
	result.Partitions = append(result.Partitions, mountedFS{o, fs.Bavail, fs.Ffree, true})
	return nil
}

func operate(ctx context.Context, disk *os.File, _ string) (any, error) {
	if err := checkGPT(disk); err != nil {
		return nil, err
	}
	for _, name := range []string{"crc16", "mbcache", "jbd2", "ext4"} {
		if err := loadModule(name); err != nil {
			return nil, err
		}
	}
	var result blockReadResult
	for i, p := range partitions {
		o, err := readSuper(disk, p)
		if err != nil {
			return nil, err
		}
		if err := observePartition(ctx, i, o, &result); err != nil {
			return nil, err
		}
	}
	if blockRead {
		return result, nil
	}
	return result.Partitions, nil
}
