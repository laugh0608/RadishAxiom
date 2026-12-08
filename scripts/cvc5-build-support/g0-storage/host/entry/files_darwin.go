//go:build darwin && arm64

package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"syscall"
)

const (
	diskBytes = 256 << 20
	dedicated = 850
)

func syncDirectory(child string) error {
	dir, err := os.Open(filepath.Dir(child))
	if err != nil {
		return err
	}
	defer dir.Close()
	return dir.Sync()
}

// All callers use constant names below already-checked root-owned directories.
func protected(path string, mode os.FileMode, gid uint32) (*os.File, error) {
	f, err := os.OpenFile(path, os.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
	if err != nil {
		return nil, err
	}
	info, err := f.Stat()
	if err == nil {
		st := info.Sys().(*syscall.Stat_t)
		if info.Mode() != mode || st.Uid != 0 || st.Gid != gid || (mode.IsRegular() && st.Nlink != 1) {
			err = fmt.Errorf("unexpected type, owner, permissions or links: %s", path)
		} else {
			err = checkACL(f)
		}
	}
	if err != nil {
		f.Close()
		return nil, err
	}
	return f, nil
}

func create(path string, mode os.FileMode) (*os.File, error) {
	f, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_EXCL|syscall.O_NOFOLLOW, mode)
	if err != nil {
		return nil, err
	}
	if err = syncDirectory(path); err != nil {
		f.Close()
		return nil, err
	}
	return f, nil
}

func claim(path string) (*os.File, error) {
	f, err := create(path, 0400)
	if err != nil {
		return nil, err
	}
	if err = f.Sync(); err != nil {
		f.Close()
		return nil, err
	}
	if err = f.Close(); err != nil {
		return nil, err
	}
	ticket, err := os.OpenFile(path, os.O_RDONLY|syscall.O_NOFOLLOW, 0)
	if err != nil {
		return nil, err
	}
	if err = syscall.Flock(int(ticket.Fd()), syscall.LOCK_EX|syscall.LOCK_NB); err != nil {
		ticket.Close()
		return nil, err
	}
	return ticket, nil
}

type imageID struct {
	Device    int32  `json:"device"`
	Inode     uint64 `json:"inode"`
	Bytes     int64  `json:"bytes"`
	Allocated int64  `json:"allocated_bytes"`
	SHA       string `json:"sha256"`
}

type allocationRule int

const (
	fullAllocation allocationRule = iota
	postExitAllocation
)

func (rule allocationRule) accepts(allocated, size int64) bool {
	if allocated <= 0 || allocated > size || allocated%512 != 0 {
		return false
	}
	return rule == postExitAllocation || (rule == fullAllocation && allocated == size)
}

func diskStat(f *os.File, size int64, rule allocationRule) (syscall.Stat_t, error) {
	var st syscall.Stat_t
	if err := syscall.Fstat(int(f.Fd()), &st); err != nil {
		return st, err
	}
	if st.Mode&syscall.S_IFMT != syscall.S_IFREG || st.Size != size || st.Nlink != 1 ||
		!rule.accepts(st.Blocks*512, size) {
		return st, fmt.Errorf("%s: mode=%#o bytes=%d links=%d allocated=%d outside image requirements",
			f.Name(), st.Mode, st.Size, st.Nlink, st.Blocks*512)
	}
	return st, nil
}

// Hash exactly one image. Optionally copy those same bytes to an exclusively created file.
func image(f *os.File, dst io.Writer, size int64, rule allocationRule) (imageID, error) {
	var id imageID
	before, err := diskStat(f, size, rule)
	if err != nil {
		return id, err
	}
	h := sha256.New()
	var writer io.Writer = h
	if dst != nil {
		writer = io.MultiWriter(dst, h)
	}
	if _, err = io.CopyN(writer, io.NewSectionReader(f, 0, size), size); err != nil {
		return id, err
	}
	after, err := diskStat(f, size, rule)
	if err != nil {
		return id, err
	}
	if before.Dev != after.Dev || before.Ino != after.Ino || before.Blocks != after.Blocks ||
		before.Ctimespec != after.Ctimespec {
		return id, fmt.Errorf("image changed during read: %s", f.Name())
	}
	return imageID{after.Dev, after.Ino, size, after.Blocks * 512, hex.EncodeToString(h.Sum(nil))}, nil
}

func readDisk(path string, rule allocationRule) (imageID, error) {
	f, err := protected(path, 0440, dedicated)
	if err != nil {
		return imageID{}, err
	}
	defer f.Close()
	return image(f, nil, diskBytes, rule)
}

// Consume the pending file's only write descriptor, including on failure.
func writePending(src, dst *os.File, size int64) (imageID, error) {
	original, err := image(src, dst, size, postExitAllocation)
	if err == nil {
		err = dst.Sync()
	}
	if closeErr := dst.Close(); err == nil {
		err = closeErr
	}
	return original, err
}

// os/exec preserves descriptors the original caller left without FD_CLOEXEC.
// Only stdio is mapped into a worker. Go opens our subsequent files close-on-exec.
func restrictInheritedFiles() error {
	dir, err := os.Open("/dev/fd")
	if err != nil {
		return err
	}
	defer dir.Close()
	names, err := dir.Readdirnames(-1)
	if err != nil {
		return err
	}
	for _, name := range names {
		fd, err := strconv.Atoi(name)
		if err != nil {
			return err
		}
		if fd < 3 {
			continue
		}
		_, _, code := syscall.Syscall(syscall.SYS_FCNTL, uintptr(fd), syscall.F_SETFD, syscall.FD_CLOEXEC)
		// Darwin fdescfs may include unused descriptor numbers.
		if code != 0 && code != syscall.EBADF {
			return fmt.Errorf("close-on-exec for fd %d: %w", fd, code)
		}
	}
	return nil
}
