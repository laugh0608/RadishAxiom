//go:build darwin && arm64

package main

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"syscall"
	"testing"
)

func scratchFile(t *testing.T, path string) *os.File {
	t.Helper()
	f, err := create(path, 0600)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { f.Close() })
	return f
}

func TestSealIsIndependentOfExistingWriter(t *testing.T) {
	dir := t.TempDir()
	src := scratchFile(t, filepath.Join(dir, "source"))
	data := bytes.Repeat([]byte{0x31}, 16384)
	if _, err := src.Write(data); err != nil {
		t.Fatal(err)
	}
	if err := src.Sync(); err != nil {
		t.Fatal(err)
	}
	dst := scratchFile(t, filepath.Join(dir, "pending"))
	before, after, err := copyImage(src, dst, int64(len(data)))
	if err != nil || before.Inode == after.Inode || after.SHA != before.SHA {
		t.Fatal(before, after, err)
	}
	path := filepath.Join(dir, "sealed")
	if err := publish(dst.Name(), path); err != nil {
		t.Fatal(err)
	}
	if _, err := src.WriteAt([]byte{0xff}, 0); err != nil {
		t.Fatal(err)
	}
	actual, err := os.ReadFile(path)
	if err != nil || !bytes.Equal(actual, data) {
		t.Fatal("old writer changed published bytes", err)
	}
	replacement := scratchFile(t, filepath.Join(dir, "other"))
	if err := publish(replacement.Name(), path); !errors.Is(err, os.ErrExist) {
		t.Fatal("overwrote existing seal", err)
	}
}

func TestImageRejectsWrongSizeAllocationAndLinks(t *testing.T) {
	dir := t.TempDir()
	f := scratchFile(t, filepath.Join(dir, "source"))
	if err := f.Truncate(16384); err != nil {
		t.Fatal(err)
	}
	if _, err := image(f, nil, 16384); err == nil {
		t.Fatal("accepted holes")
	}
	if _, err := f.Write(make([]byte, 16384)); err != nil {
		t.Fatal(err)
	}
	if err := f.Sync(); err != nil {
		t.Fatal(err)
	}
	if _, err := image(f, nil, 8192); err == nil {
		t.Fatal("accepted wrong length")
	}
	if err := os.Link(f.Name(), filepath.Join(dir, "alias")); err != nil {
		t.Fatal(err)
	}
	if _, err := image(f, nil, 16384); err == nil {
		t.Fatal("accepted hard link")
	}
	link := filepath.Join(dir, "link")
	if err := os.Symlink(f.Name(), link); err != nil {
		t.Fatal(err)
	}
	if _, err := protected(link, 0600, 0); !errors.Is(err, syscall.ELOOP) {
		t.Fatal("followed symlink", err)
	}
}

func TestOnlyOneReservationSurvives(t *testing.T) {
	path := filepath.Join(t.TempDir(), "attempt")
	results := make(chan error, 2)
	for range 2 {
		go func() {
			f, err := claim(path)
			if f != nil {
				f.Close()
			}
			results <- err
		}()
	}
	first, second := <-results, <-results
	if (first == nil) == (second == nil) {
		t.Fatal(first, second)
	}
	if _, err := claim(path); !errors.Is(err, os.ErrExist) {
		t.Fatal("accepted retry", err)
	}
}

func TestReceiptBoundAndInheritedDescriptors(t *testing.T) {
	f := scratchFile(t, filepath.Join(t.TempDir(), "out"))
	b := boundedFile{f, 4}
	if n, err := b.Write([]byte("12345")); n != 4 || err == nil {
		t.Fatal(n, err)
	}
	data, err := os.ReadFile(f.Name())
	if err != nil || string(data) != "1234" {
		t.Fatal(data, err)
	}
	fd, err := syscall.Dup(int(f.Fd()))
	if err != nil {
		t.Fatal(err)
	}
	defer syscall.Close(fd)
	if err := restrictInheritedFiles(); err != nil {
		t.Fatal(err)
	}
	flags, _, code := syscall.Syscall(syscall.SYS_FCNTL, uintptr(fd), syscall.F_GETFD, 0)
	if code != 0 || flags&syscall.FD_CLOEXEC == 0 {
		t.Fatal("unmapped fd would survive exec", flags, code)
	}
}

func TestReadAdmissionRejectsActiveAndFailedPreparation(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "prepare.attempt")
	active, err := claim(path)
	if err != nil {
		t.Fatal(err)
	}
	defer active.Close()
	reader, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer reader.Close()
	if err := finishedPreparation(reader, dir); !errors.Is(err, syscall.EWOULDBLOCK) {
		t.Fatal("concurrent read admission", err)
	}
	if err := active.Close(); err != nil {
		t.Fatal(err)
	}
	if err := finishedPreparation(reader, dir); err != nil {
		t.Fatal(err)
	}
	f := scratchFile(t, filepath.Join(dir, "prepare.failed.pending"))
	if err := finishedPreparation(reader, dir); err == nil {
		t.Fatal("accepted incomplete failure receipt")
	}
	if err := publish(f.Name(), filepath.Join(dir, "prepare.failed")); err != nil {
		t.Fatal(err)
	}
	if err := finishedPreparation(reader, dir); err == nil {
		t.Fatal("accepted failed preparation")
	}
}
