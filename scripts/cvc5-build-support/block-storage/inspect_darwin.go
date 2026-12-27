//go:build darwin && arm64

// Offline byte inspection of a regular file. Host ownership and VM exit are
// established separately by the protected handoff.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"syscall"
)

type diskReview struct {
	Bytes      int64           `json:"bytes"`
	SHA256     string          `json:"disk_sha256"`
	Allocated  int64           `json:"allocated_bytes"`
	Device     int32           `json:"host_device"`
	Inode      uint64          `json:"host_inode"`
	Partitions []fsObservation `json:"partitions"`
}

func inspect(path string) (diskReview, error) {
	var out diskReview
	fd, err := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_CLOEXEC|syscall.O_NONBLOCK, 0)
	if err != nil {
		return out, err
	}
	f := os.NewFile(uintptr(fd), path)
	defer f.Close()
	var before, after, atPath syscall.Stat_t
	if err := syscall.Fstat(fd, &before); err != nil {
		return out, err
	}
	if before.Mode&syscall.S_IFMT != syscall.S_IFREG || before.Size != diskBytes || before.Nlink != 1 {
		return out, fmt.Errorf("expected one single-link 256 MiB regular file")
	}
	if err := checkGPT(f); err != nil {
		return out, err
	}
	for _, p := range partitions {
		o, err := readSuper(f, p)
		if err != nil {
			return out, err
		}
		out.Partitions = append(out.Partitions, o)
	}
	out.SHA256, err = diskDigest(f)
	if err != nil {
		return out, err
	}
	if err := syscall.Fstat(fd, &after); err != nil {
		return out, err
	}
	if err := syscall.Lstat(path, &atPath); err != nil {
		return out, err
	}
	if before.Ctimespec != after.Ctimespec || before.Size != after.Size || after.Nlink != 1 ||
		atPath.Dev != after.Dev || atPath.Ino != after.Ino || atPath.Ctimespec != after.Ctimespec {
		return out, fmt.Errorf("image changed during inspection")
	}
	out.Device, out.Inode, out.Bytes, out.Allocated = after.Dev, after.Ino, after.Size, after.Blocks*512
	return out, nil
}

func readFrame(path string) ([]byte, error) {
	fd, err := syscall.Open(path, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_CLOEXEC|syscall.O_NONBLOCK, 0)
	if err != nil {
		return nil, err
	}
	f := os.NewFile(uintptr(fd), path)
	defer f.Close()
	st, err := f.Stat()
	if err != nil {
		return nil, err
	}
	if !st.Mode().IsRegular() || st.Size() < 2 || st.Size() > 8192 {
		return nil, fmt.Errorf("invalid frame type or size")
	}
	b, err := io.ReadAll(io.LimitReader(f, 8193))
	if err != nil {
		return nil, err
	}
	if int64(len(b)) != st.Size() {
		return nil, fmt.Errorf("frame length changed")
	}
	return b, nil
}

// Canonical re-encoding checks exact fields, types, ordering, single LF and
// duplicate keys against the guest encoding. It does not authenticate the VM.
func matchFrame(raw []byte, role string, disk diskReview) (string, error) {
	var header struct {
		Boot   string          `json:"boot_id"`
		Result json.RawMessage `json:"result"`
	}
	if err := json.Unmarshal(raw, &header); err != nil {
		return "", err
	}
	if !bootPattern.MatchString(header.Boot) || header.Boot == "00000000-0000-0000-0000-000000000000" {
		return "", fmt.Errorf("invalid boot ID")
	}
	expected := receipt{Format: frameFormat, Role: role, Boot: header.Boot, Device: diskID, ReadOnly: role == "read", SHA256: disk.SHA256, Result: disk.Partitions}
	if role == "read" {
		var rows []mountedFS
		if err := json.Unmarshal(header.Result, &rows); err != nil {
			return "", err
		}
		if len(rows) != len(partitions) {
			return "", fmt.Errorf("unexpected partition count")
		}
		for i, r := range rows {
			if r.fsObservation != disk.Partitions[i] || !r.MountReadOnly || r.Available > uint64(r.Free) ||
				r.AvailableInodes == 0 || r.AvailableInodes > uint64(r.FreeInodes) || (i == 1 && r.Available < 32768) {
				return "", fmt.Errorf("readback identity or available space on %s", partitions[i].label)
			}
		}
		expected.Result = rows
	}
	wire, err := json.Marshal(expected)
	if err != nil {
		return "", err
	}
	if !bytes.Equal(raw, append(wire, '\n')) {
		return "", fmt.Errorf("%s frame differs from expected role, disk or schema", role)
	}
	return header.Boot, nil
}

func runInspect(args []string) error {
	if len(args) < 1 || len(args) > 3 {
		return fmt.Errorf("usage: storage-inspect IMAGE [PREPARE-FRAME [READ-FRAME]]")
	}
	out, err := inspect(args[0])
	if err != nil {
		return err
	}
	var first string
	for i, path := range args[1:] {
		b, err := readFrame(path)
		if err != nil {
			return err
		}
		role := []string{"prepare", "read"}[i]
		boot, err := matchFrame(b, role, out)
		if err != nil {
			return err
		}
		if boot == first {
			return fmt.Errorf("same boot ID for both roles")
		}
		first = boot
	}
	return json.NewEncoder(os.Stdout).Encode(out)
}

func main() {
	if err := runInspect(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
