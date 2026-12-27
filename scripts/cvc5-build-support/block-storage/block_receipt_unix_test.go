//go:build linux || darwin

package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

func blockReceiptFixture(t *testing.T) (string, string, syscall.Stat_t) {
	t.Helper()
	mount := t.TempDir()
	dir := filepath.Join(mount, blockReceiptDir)
	if err := os.Mkdir(dir, 0o700); err != nil {
		t.Fatal(err)
	}
	var st syscall.Stat_t
	if err := syscall.Stat(dir, &st); err != nil {
		t.Fatal(err)
	}
	return mount, filepath.Join(dir, blockReceiptFinal), st
}

func TestCaptureBlockReceiptPreservesMaximumFrame(t *testing.T) {
	mount, path, st := blockReceiptFixture(t)
	const payload = `{ "case": "synthetic" }` + "\n"
	input := append(bytes.Repeat([]byte{' '}, storageFrameLimit-len(payload)), payload...)
	if err := os.WriteFile(path, input, 0o600); err != nil {
		t.Fatal(err)
	}
	capture, err := captureBlockReceipt(mount, uint64(st.Dev), st.Uid, st.Gid, partitions[1].fsUUID)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(capture.Raw, input) || capture.SHA256 != fmt.Sprintf("%x", sha256.Sum256(input)) ||
		capture.RecordsUUID != partitions[1].fsUUID {
		t.Fatalf("capture differs from the original bytes or identity")
	}
	row := receipt{
		Format: frameFormat, Role: "block-read", Boot: "22222222-2222-4222-8222-222222222222",
		Device: diskID, ReadOnly: true, SHA256: strings.Repeat("a", 64),
		Result: blockReadResult{[]mountedFS{{}, {}}, capture},
	}
	frame, err := json.Marshal(row)
	if err != nil || len(frame)+1 > blockReadFrameLimit || len(frame)+1 <= storageFrameLimit {
		t.Fatalf("unexpected maximum-payload serial frame: %d bytes, %v", len(frame)+1, err)
	}
	var decoded struct{ Result blockReadResult }
	if err := json.Unmarshal(frame, &decoded); err != nil || !bytes.Equal(decoded.Result.Receipt.Raw, input) {
		t.Fatalf("serial round trip changed bytes: %v", err)
	}
}

func TestCaptureBlockReceiptRejectsIncompleteOrAliasedPublication(t *testing.T) {
	for _, name := range []string{"missing", "pending", "directory symlink", "symlink", "hard link", "mode", "oversize", "short", "multiple lines", "wrong device"} {
		t.Run(name, func(t *testing.T) {
			mount, path, st := blockReceiptFixture(t)
			input := []byte("{}\n")
			mode := os.FileMode(0o600)
			device := uint64(st.Dev)
			switch name {
			case "mode":
				mode = 0o644
			case "oversize":
				input = append(bytes.Repeat([]byte{' '}, storageFrameLimit), input...)
			case "short":
				input = []byte("{}")
			case "multiple lines":
				input = []byte("{}\n{}\n")
			case "wrong device":
				device++
			}
			if name != "missing" {
				if err := os.WriteFile(path, input, mode); err != nil {
					t.Fatal(err)
				}
			}
			var err error
			switch name {
			case "pending":
				err = os.WriteFile(filepath.Join(filepath.Dir(path), blockReceiptPending), input, mode)
			case "symlink":
				target := filepath.Join(mount, "other.json")
				if err := os.Rename(path, target); err != nil {
					t.Fatal(err)
				}
				err = os.Symlink(target, path)
			case "directory symlink":
				dir, target := filepath.Dir(path), filepath.Join(mount, "other")
				if err := os.Rename(dir, target); err != nil {
					t.Fatal(err)
				}
				err = os.Symlink(target, dir)
			case "hard link":
				err = os.Link(path, filepath.Join(mount, "alias.json"))
			case "mode":
				err = os.Chmod(path, mode)
			}
			if err != nil {
				t.Fatal(err)
			}
			if capture, err := captureBlockReceipt(mount, device, st.Uid, st.Gid, partitions[1].fsUUID); err == nil || capture.Raw != nil {
				t.Fatalf("unexpected capture: %v", err)
			}
		})
	}
}
