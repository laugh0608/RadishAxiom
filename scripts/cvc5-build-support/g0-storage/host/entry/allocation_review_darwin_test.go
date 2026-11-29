//go:build darwin && arm64 && g0allocationreview

package main

import (
	"bytes"
	"crypto/sha256"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"syscall"
	"testing"
	"unsafe"
)

// Darwin arm64 sys/fcntl.h: F_PUNCHHOLE, fpunchhole_t (flags and reserved are zero).
func punchZeroRange(t *testing.T, f *os.File, offset, length int64) {
	t.Helper()
	const punchHole = 99
	hole := struct {
		flags, reserved uint32
		offset, length  int64
	}{offset: offset, length: length}
	_, _, errno := syscall.Syscall(syscall.SYS_FCNTL, f.Fd(), punchHole, uintptr(unsafe.Pointer(&hole)))
	if errno != 0 {
		t.Fatalf("deallocate synthetic zero range: %v", errno)
	}
	if err := f.Sync(); err != nil {
		t.Fatal(err)
	}
}

// A controlled hole in an already-zero range changes allocation while keeping
// the original file, length and logical bytes. No guest or protected path is used.
func TestG0AllocationAcrossSeal(t *testing.T) {
	const size = 256 << 10
	const rangeSize = 64 << 10
	payload := bytes.Repeat([]byte{0xa5}, size)
	clear(payload[rangeSize : 2*rangeSize])
	want := fmt.Sprintf("%x", sha256.Sum256(payload))
	dir := t.TempDir()
	writer := scratchFile(t, filepath.Join(dir, "source"))
	if _, err := writer.Write(payload); err != nil {
		t.Fatal(err)
	}
	if err := writer.Sync(); err != nil {
		t.Fatal(err)
	}
	initial, err := image(writer, nil, size)
	if err != nil || initial.SHA != want {
		t.Fatal("initial dense image", initial, err)
	}

	punchZeroRange(t, writer, rangeSize, rangeSize)
	source, err := os.Open(writer.Name())
	if err != nil {
		t.Fatal(err)
	}
	defer source.Close()
	var before, after syscall.Stat_t
	if err := syscall.Fstat(int(source.Fd()), &before); err != nil {
		t.Fatal(err)
	}
	allocated := before.Blocks * 512
	if before.Dev != initial.Device || before.Ino != initial.Inode || before.Size != size ||
		before.Nlink != 1 || allocated <= 0 || allocated >= size {
		t.Fatalf("expected same single-link file with reduced allocation: %+v", before)
	}
	if _, err := diskStat(source, size); err == nil {
		t.Fatal("full-allocation check accepted the deallocated range")
	}

	// A new inode can have the expected digest yet still be underallocated.
	sparseCopy := scratchFile(t, filepath.Join(dir, "sparse-copy"))
	if _, err := sparseCopy.Write(payload); err != nil {
		t.Fatal(err)
	}
	if err := sparseCopy.Sync(); err != nil {
		t.Fatal(err)
	}
	punchZeroRange(t, sparseCopy, rangeSize, rangeSize)
	sparseStat, err := diskStat(sparseCopy, size)
	if err == nil || sparseStat.Ino == initial.Inode || sparseStat.Size != size ||
		sparseStat.Blocks <= 0 || sparseStat.Blocks*512 >= size {
		t.Fatalf("expected a distinct, underallocated destination: %+v, %v", sparseStat, err)
	}
	sparseBytes, err := os.ReadFile(sparseCopy.Name())
	if err != nil || !bytes.Equal(sparseBytes, payload) {
		t.Fatal("invalid sparse control", err)
	}
	if _, err := image(sparseCopy, nil, size); err == nil {
		t.Fatal("sealed-image check accepted sparse destination with matching bytes")
	}

	// For this review only, materialize every logical byte from the read-only
	// source into a new file; retain the production full-allocation check on it.
	pending := scratchFile(t, filepath.Join(dir, "pending"))
	h := sha256.New()
	if _, err := io.CopyN(io.MultiWriter(pending, h), io.NewSectionReader(source, 0, size), size); err != nil {
		t.Fatal(err)
	}
	if err := syscall.Fstat(int(source.Fd()), &after); err != nil {
		t.Fatal(err)
	}
	if after.Ctimespec != before.Ctimespec || after.Blocks != before.Blocks || fmt.Sprintf("%x", h.Sum(nil)) != want {
		t.Fatal("source changed or logical bytes differed from the fixture")
	}
	if err := pending.Chmod(0400); err != nil {
		t.Fatal(err)
	}
	if err := pending.Sync(); err != nil {
		t.Fatal(err)
	}
	if err := pending.Close(); err != nil {
		t.Fatal(err)
	}
	copyFD, err := os.Open(pending.Name())
	if err != nil {
		t.Fatal(err)
	}
	defer copyFD.Close()
	sealed, err := image(copyFD, nil, size)
	if err != nil || sealed.Device != initial.Device || sealed.Inode == initial.Inode || sealed.SHA != want {
		t.Fatal("dense copy readback", sealed, err)
	}
	final := filepath.Join(dir, "sealed")
	if err := publish(pending.Name(), final); err != nil {
		t.Fatal(err)
	}
	if _, err := writer.WriteAt([]byte{0xff}, 0); err != nil {
		t.Fatal(err)
	}
	published, err := os.Open(final)
	if err != nil {
		t.Fatal(err)
	}
	defer published.Close()
	got, err := image(published, nil, size)
	if err != nil || got != sealed {
		t.Fatal("published inode, allocation or bytes changed after a write to the source", got, err)
	}
	t.Logf("logical=%d initial_allocated=%d source_allocated=%d rejected_copy_allocated=%d sealed_allocated=%d sha256=%s",
		size, initial.Allocated, allocated, sparseStat.Blocks*512, sealed.Allocated, want)
}
