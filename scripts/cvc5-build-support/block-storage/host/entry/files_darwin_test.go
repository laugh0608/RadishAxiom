//go:build darwin && arm64

package main

import (
	"bytes"
	"errors"
	"io"
	"os"
	"path/filepath"
	"strings"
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
	size := int64(len(data))
	before, err := writePending(src, dst, size)
	if err != nil {
		t.Fatal(err)
	}
	sealed, err := os.Open(dst.Name())
	if err != nil {
		t.Fatal(err)
	}
	defer sealed.Close()
	after, err := image(sealed, nil, size, fullAllocation)
	if err != nil {
		t.Fatal(err)
	}
	if err := (handoff{before, after}).validate(size); err != nil {
		t.Fatal(err)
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
	if _, err := image(f, nil, 16384, fullAllocation); err == nil {
		t.Fatal("accepted holes")
	}
	if _, err := image(f, nil, 16384, postExitAllocation); err == nil {
		t.Fatal("accepted an entirely unallocated original")
	}
	if _, err := f.Write(make([]byte, 16384)); err != nil {
		t.Fatal(err)
	}
	if err := f.Sync(); err != nil {
		t.Fatal(err)
	}
	if _, err := image(f, nil, 8192, postExitAllocation); err == nil {
		t.Fatal("accepted wrong length")
	}
	if err := os.Link(f.Name(), filepath.Join(dir, "alias")); err != nil {
		t.Fatal(err)
	}
	if _, err := image(f, nil, 16384, fullAllocation); err == nil {
		t.Fatal("accepted hard link")
	}
	if _, err := image(f, nil, 16384, postExitAllocation); err == nil {
		t.Fatal("accepted a linked original after exit")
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
	if err := finishedAttempt(reader, dir, "prepare"); !errors.Is(err, syscall.EWOULDBLOCK) {
		t.Fatal("concurrent read admission", err)
	}
	if err := active.Close(); err != nil {
		t.Fatal(err)
	}
	if err := finishedAttempt(reader, dir, "prepare"); err != nil {
		t.Fatal(err)
	}
	f := scratchFile(t, filepath.Join(dir, "prepare.failed.pending"))
	if err := finishedAttempt(reader, dir, "prepare"); err == nil {
		t.Fatal("accepted incomplete failure receipt")
	}
	if err := publish(f.Name(), filepath.Join(dir, "prepare.failed")); err != nil {
		t.Fatal(err)
	}
	if err := finishedAttempt(reader, dir, "prepare"); err == nil {
		t.Fatal("accepted failed preparation")
	}
}

func TestHandoffBindsEachStage(t *testing.T) {
	const size = 16384
	sha := strings.Repeat("ab", 32)
	valid := handoff{imageID{1, 17, size, size / 2, sha}, imageID{1, 18, size, size, sha}}
	if err := valid.validate(size); err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		name string
		edit func(*handoff)
	}{
		{"missing device", func(h *handoff) { h.Source.Device, h.Sealed.Device = 0, 0 }},
		{"cross device", func(h *handoff) { h.Sealed.Device++ }},
		{"same inode", func(h *handoff) { h.Sealed.Inode = h.Source.Inode }},
		{"missing inode", func(h *handoff) { h.Source.Inode = 0 }},
		{"short source", func(h *handoff) { h.Source.Bytes-- }},
		{"short seal", func(h *handoff) { h.Sealed.Bytes-- }},
		{"unallocated source", func(h *handoff) { h.Source.Allocated = 0 }},
		{"excess source", func(h *handoff) { h.Source.Allocated = size + 512 }},
		{"unaligned source", func(h *handoff) { h.Source.Allocated++ }},
		{"sparse seal", func(h *handoff) { h.Sealed.Allocated -= 512 }},
		{"changed digest", func(h *handoff) { h.Sealed.SHA = strings.Repeat("cd", 32) }},
		{"malformed digest", func(h *handoff) { h.Source.SHA, h.Sealed.SHA = "x", "x" }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			h := valid
			tc.edit(&h)
			if err := h.validate(size); err == nil {
				t.Fatal("accepted invalid handoff", h)
			}
		})
	}
}

func TestInspectionMustMatchSupervisor(t *testing.T) {
	want := imageID{1, 17, 16384, 8192, strings.Repeat("ab", 32)}
	raw := `{"host_device":1,"host_inode":17,"bytes":16384,"allocated_bytes":8192,"disk_sha256":"` + want.SHA + `","partitions":[]}`
	if err := matchInspection(strings.NewReader(raw), want); err != nil {
		t.Fatal(err)
	}
	for _, invalid := range []string{
		strings.Replace(raw, want.SHA, strings.Repeat("cd", 32), 1), strings.Replace(raw, "8192", "4096", 1),
		strings.Replace(raw, "16384", "8192", 1), strings.Replace(raw, ":17", ":16", 1),
		strings.Replace(raw, ":1,", ":2,", 1), raw[:len(raw)-1], raw + strings.Repeat(" ", 8192),
	} {
		if err := matchInspection(strings.NewReader(invalid), want); err == nil {
			t.Fatal("accepted invalid inspection")
		}
	}
}

type writeFunc func([]byte) (int, error)

func (fn writeFunc) Write(p []byte) (int, error) { return fn(p) }

func TestPostExitCopyRejectsChangesAndWriteFailures(t *testing.T) {
	const size = 16384
	src := scratchFile(t, filepath.Join(t.TempDir(), "source"))
	if _, err := src.Write(bytes.Repeat([]byte{0x31}, size)); err != nil {
		t.Fatal(err)
	}
	if err := src.Sync(); err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		name string
		dst  writeFunc
		want error
	}{
		{"short write", func(p []byte) (int, error) { return len(p) - 1, nil }, io.ErrShortWrite},
		{"out of space", func([]byte) (int, error) { return 0, syscall.ENOSPC }, syscall.ENOSPC},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if _, err := image(src, tc.dst, size, postExitAllocation); !errors.Is(err, tc.want) {
				t.Fatal(err)
			}
		})
	}
	mutate := writeFunc(func(p []byte) (int, error) {
		_, err := src.WriteAt([]byte{0xff}, 0)
		return len(p), err
	})
	if _, err := image(src, mutate, size, postExitAllocation); err == nil {
		t.Fatal("accepted a same-length change during copying")
	}
}
