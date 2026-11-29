package main

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"testing"
)

func TestFrames(t *testing.T) {
	d := diskReview{SHA256: strings.Repeat("a", 64)}
	var reads []mountedFS
	for _, p := range partitions {
		o, err := readSuper(example(), p)
		if err != nil {
			t.Fatal(err)
		}
		d.Partitions = append(d.Partitions, o)
		reads = append(reads, mountedFS{o, uint64(o.Free), uint64(o.FreeInodes), true})
	}
	for _, role := range []string{"prepare", "read"} {
		row := receipt{Format: frameFormat, Role: role, Boot: "64542fa1-cc76-4f79-9676-f7998bf4ef3d", Device: diskID, ReadOnly: role == "read", SHA256: d.SHA256, Result: d.Partitions}
		if role == "read" {
			row.Result = reads
		}
		raw, err := json.Marshal(row)
		if err != nil {
			t.Fatal(err)
		}
		raw = append(raw, '\n')
		if _, err := matchFrame(raw, role, d); err != nil {
			t.Fatal(err)
		}
		bad := map[string][]byte{
			"two frames":        append(append([]byte(nil), raw...), raw...),
			"duplicate key":     append([]byte(`{"format":"bad",`), raw[1:]...),
			"wrong digest":      bytes.Replace(raw, []byte(d.SHA256), []byte(strings.Repeat("b", 64)), 1),
			"swapped partition": bytes.Replace(raw, []byte(`"label":"work"`), []byte(`"label":"records"`), 1),
			"omitted LF":        raw[:len(raw)-1],
		}
		if role == "read" {
			bad["insufficient available"] = bytes.Replace(raw, []byte(`"statfs_available_blocks":40000`), []byte(`"statfs_available_blocks":32767`), 1)
		}
		for name, b := range bad {
			t.Run(role+" "+name, func(t *testing.T) {
				if _, err := matchFrame(b, role, d); err == nil {
					t.Fatal("accepted invalid frame")
				}
			})
		}
	}
}
func TestInputTypeAndLength(t *testing.T) {
	root := t.TempDir()
	short := filepath.Join(root, "short")
	link := filepath.Join(root, "link")
	fifo := filepath.Join(root, "fifo")
	if err := os.WriteFile(short, []byte{0}, 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(short, link); err != nil {
		t.Fatal(err)
	}
	if err := syscall.Mkfifo(fifo, 0600); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{short, link, root, fifo} {
		if _, err := inspect(name); err == nil {
			t.Fatalf("accepted %s", name)
		}
	}
}
