//go:build linux && arm64 && g0prepare && !g0read && !g0blockread

package main

import (
	"context"
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"syscall"
)

const role = "prepare"
const expectedRO = 0
const serialFrameLimit = storageFrameLimit

type tailLog []byte

func (b *tailLog) Write(p []byte) (int, error) {
	const limit = 1024
	n := len(p)
	if n >= limit {
		*b = append((*b)[:0], p[n-limit:]...)
	} else {
		if extra := len(*b) + n - limit; extra > 0 {
			*b = (*b)[extra:]
		}
		*b = append(*b, p...)
	}
	return n, nil
}

func tool(ctx context.Context, path, input string, args ...string) error {
	cmd := exec.CommandContext(ctx, path, args...)
	cmd.Env = []string{"PATH=/sbin", "LC_ALL=C", "TERM=dumb", "HOME=/", "MKE2FS_CONFIG=/etc/mke2fs.conf"}
	cmd.Stdin = strings.NewReader(input)
	var diag tailLog
	cmd.Stdout = &diag
	cmd.Stderr = &diag
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s: %w: %s", path, err, diag)
	}
	return nil
}

func operate(ctx context.Context, disk *os.File) (any, error) {
	buf := make([]byte, 1024*1024)
	for offset := int64(0); offset < diskBytes; offset += int64(len(buf)) {
		if err := ctx.Err(); err != nil {
			return nil, err
		}
		if n, err := disk.ReadAt(buf, offset); err != nil || n != len(buf) {
			return nil, fmt.Errorf("blank disk read at %d: %d: %v", offset, n, err)
		}
		if !allZero(buf) {
			return nil, fmt.Errorf("input is not an all-zero fixture at %d", offset)
		}
	}
	var script strings.Builder
	fmt.Fprintf(&script, "label: gpt\nlabel-id: %s\nunit: sectors\nfirst-lba: 2048\nlast-lba: %d\n\n", diskGUID, lastSector-33)
	for _, p := range partitions {
		fmt.Fprintf(&script, "start=%d, size=%d, type=%s, uuid=%s, name=\"%s\"\n", p.start, p.sectors, linuxData, p.guid, p.label)
	}
	if err := tool(ctx, "/sbin/sfdisk", script.String(), "--wipe", "never", "--wipe-partitions", "never", "/dev/vda"); err != nil {
		return nil, err
	}
	if err := checkGPT(disk); err != nil {
		return nil, err
	}
	for i, p := range partitions {
		f, err := partitionDevice(ctx, i)
		if err != nil {
			return nil, err
		}
		if err = f.Close(); err != nil {
			return nil, err
		}
		name := fmt.Sprintf("/dev/vda%d", i+1)
		err = tool(ctx, "/sbin/mke2fs", "", "-t", "ext4", "-b", "4096", "-I", "256", "-N", strconv.Itoa(int(p.inodes)),
			"-m", "0", "-U", p.fsUUID, "-L", p.label, "-E", "nodiscard,lazy_itable_init=0,lazy_journal_init=0", name, strconv.Itoa(int(p.sectors/8)))
		if err != nil {
			return nil, err
		}
	}
	// The blank check read the whole-device cache; mkfs wrote through the two
	// partition devices. Flush writes and discard the old whole-device pages
	// before reading metadata and hashing through the whole-disk descriptor.
	syscall.Sync()
	const blkFlsBuf = 0x1261
	if _, _, errno := syscall.Syscall(syscall.SYS_IOCTL, disk.Fd(), blkFlsBuf, 0); errno != 0 {
		return nil, fmt.Errorf("refresh formatted disk: %w", errno)
	}
	var reports []fsObservation
	for _, p := range partitions {
		o, err := readSuper(disk, p)
		if err != nil {
			return nil, err
		}
		reports = append(reports, o)
	}
	if err := checkGPT(disk); err != nil {
		return nil, err
	}
	return reports, nil
}
