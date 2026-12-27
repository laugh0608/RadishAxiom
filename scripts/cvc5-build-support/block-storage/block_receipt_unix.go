//go:build linux || darwin

package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"syscall"
	"unicode/utf8"
)

const (
	storageFrameLimit   = 8192
	blockReadFrameLimit = 16384
	blockReceiptDir     = "g0-block"
	blockReceiptPending = "receipt.pending"
	blockReceiptFinal   = "receipt.json"
	blockWorkMount      = "/block-work"
	blockRecordsMount   = "/block-records"
)

type blockReceiptCapture struct {
	RecordsUUID string `json:"records_uuid"`
	SHA256      string `json:"sha256"`
	Raw         []byte `json:"bytes_base64"`
}

type blockReadResult struct {
	Partitions []mountedFS         `json:"partitions"`
	Receipt    blockReceiptCapture `json:"receipt"`
}

// The guest calls captureBlockReceipt only while its validated records mount
// is read-only. The fixed paths therefore stay stable between the opens.
func captureBlockReceipt(mount string, device uint64, uid, gid uint32, uuid string) (blockReceiptCapture, error) {
	var capture blockReceiptCapture
	dir := filepath.Join(mount, blockReceiptDir)
	dirFD, err := syscall.Open(dir, syscall.O_RDONLY|syscall.O_DIRECTORY|syscall.O_NOFOLLOW|syscall.O_CLOEXEC, 0)
	if err != nil {
		return capture, fmt.Errorf("open private records directory: %w", err)
	}
	defer syscall.Close(dirFD)
	var st syscall.Stat_t
	if err := syscall.Fstat(dirFD, &st); err != nil {
		return capture, fmt.Errorf("stat private records directory: %w", err)
	}
	if uint64(st.Dev) != device || st.Uid != uid || st.Gid != gid || st.Mode != syscall.S_IFDIR|0o700 {
		return capture, fmt.Errorf("wrong private records directory device, owner or mode")
	}
	if _, err := os.Lstat(filepath.Join(dir, blockReceiptPending)); !errors.Is(err, os.ErrNotExist) {
		if err != nil {
			return capture, fmt.Errorf("check for pending receipt: %w", err)
		}
		return capture, fmt.Errorf("pending receipt is still present")
	}
	path := filepath.Join(dir, blockReceiptFinal)
	fd, err := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_CLOEXEC|syscall.O_NONBLOCK, 0)
	if err != nil {
		return capture, fmt.Errorf("open published receipt: %w", err)
	}
	f := os.NewFile(uintptr(fd), path)
	defer f.Close()
	if err := syscall.Fstat(fd, &st); err != nil {
		return capture, fmt.Errorf("stat published receipt: %w", err)
	}
	if uint64(st.Dev) != device || st.Uid != uid || st.Gid != gid || st.Mode != syscall.S_IFREG|0o600 || st.Nlink != 1 ||
		st.Size < 1 || st.Size > storageFrameLimit {
		return capture, fmt.Errorf("invalid published receipt identity, mode, link count or length")
	}
	raw, err := io.ReadAll(io.LimitReader(f, storageFrameLimit+1))
	if err != nil {
		return capture, fmt.Errorf("read published receipt: %w", err)
	}
	if int64(len(raw)) != st.Size || raw[len(raw)-1] != '\n' || bytes.Count(raw, []byte{'\n'}) != 1 ||
		!utf8.Valid(raw) || !json.Valid(raw) {
		return capture, fmt.Errorf("published receipt is not a complete UTF-8 JSON line")
	}
	return blockReceiptCapture{uuid, fmt.Sprintf("%x", sha256.Sum256(raw)), raw}, nil
}
