// The private G0 fixture uses two fixed partitions in one 256 MiB image.
package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/binary"
	"fmt"
	"hash/crc32"
	"io"
	"regexp"
)

const (
	sectorSize = 512
	diskBytes  = 256 << 20
	lastSector = diskBytes/sectorSize - 1
	diskGUID   = "76e7795b-8d0c-5e7d-9a74-87526d8bd03e"
	linuxData  = "0fc63daf-8483-4772-8e79-3d69d8477de4"
)

type partition struct {
	label, guid, fsUUID    string
	start, sectors, inodes uint32
}

var partitions = [...]partition{
	{"work", "28ae8d9a-0f9f-5aa6-9dbe-9c9bffe92038", "a2b93e7a-8c40-5deb-9f88-bfc944091a04", 2048, 131072, 4096},
	{"records", "d2df1ec6-074b-52fa-9187-57ac7045b6d9", "c9d9c92d-5fd1-5179-94f1-560c4f2e5c91", 133120, 389120, 12160},
}

var le = binary.LittleEndian

func uuidText(b []byte) string {
	return fmt.Sprintf("%x-%x-%x-%x-%x", b[:4], b[4:6], b[6:8], b[8:10], b[10:16])
}

func gptGUID(b []byte) string {
	return fmt.Sprintf("%08x-%04x-%04x-%x-%x", le.Uint32(b), le.Uint16(b[4:]), le.Uint16(b[6:]), b[8:10], b[10:16])
}

func readAt(r io.ReaderAt, offset int64, size int) ([]byte, error) {
	buf := make([]byte, size)
	n, err := r.ReadAt(buf, offset)
	if err != nil {
		return nil, err
	}
	if n != size {
		return nil, io.ErrUnexpectedEOF
	}
	return buf, nil
}

func gptTable(r io.ReaderAt, here, other, table int64) ([]byte, error) {
	h, err := readAt(r, here*sectorSize, sectorSize)
	if err != nil {
		return nil, err
	}
	if string(h[:8]) != "EFI PART" || le.Uint32(h[8:]) != 0x10000 || le.Uint32(h[12:]) != 92 ||
		le.Uint32(h[20:]) != 0 || le.Uint64(h[24:]) != uint64(here) || le.Uint64(h[32:]) != uint64(other) ||
		le.Uint64(h[40:]) != 2048 || le.Uint64(h[48:]) != lastSector-33 || gptGUID(h[56:72]) != diskGUID ||
		le.Uint64(h[72:]) != uint64(table) || le.Uint32(h[80:]) != 128 || le.Uint32(h[84:]) != 128 {
		return nil, fmt.Errorf("GPT geometry at sector %d", here)
	}
	stored := le.Uint32(h[16:])
	clear(h[16:20])
	if crc32.ChecksumIEEE(h[:92]) != stored {
		return nil, fmt.Errorf("GPT header CRC at sector %d", here)
	}
	entries, err := readAt(r, table*sectorSize, 128*128)
	if err != nil {
		return nil, err
	}
	if crc32.ChecksumIEEE(entries) != le.Uint32(h[88:]) {
		return nil, fmt.Errorf("GPT array CRC at sector %d", table)
	}
	return entries, nil
}

func checkGPT(r io.ReaderAt) error {
	mbr, err := readAt(r, 0, sectorSize)
	if err != nil {
		return err
	}
	if le.Uint16(mbr[510:]) != 0xaa55 || mbr[446] != 0 || mbr[450] != 0xee ||
		le.Uint32(mbr[454:]) != 1 || le.Uint32(mbr[458:]) != lastSector || !allZero(mbr[462:510]) {
		return fmt.Errorf("protective MBR")
	}
	a, err := gptTable(r, 1, lastSector, 2)
	if err != nil {
		return err
	}
	b, err := gptTable(r, lastSector, 1, lastSector-32)
	if err != nil {
		return err
	}
	if !bytes.Equal(a, b) || !allZero(a[len(partitions)*128:]) {
		return fmt.Errorf("GPT copies or unused entries")
	}
	for i, p := range partitions {
		e := a[i*128 : (i+1)*128]
		var name [72]byte
		for j, c := range p.label {
			le.PutUint16(name[j*2:], uint16(c))
		}
		if gptGUID(e[:16]) != linuxData || gptGUID(e[16:32]) != p.guid || le.Uint64(e[32:]) != uint64(p.start) ||
			le.Uint64(e[40:]) != uint64(p.start+p.sectors-1) || le.Uint64(e[48:]) != 0 || !bytes.Equal(e[56:], name[:]) {
			return fmt.Errorf("GPT entry %s", p.label)
		}
	}
	return nil
}

func allZero(b []byte) bool {
	for _, v := range b {
		if v != 0 {
			return false
		}
	}
	return true
}

func diskDigest(r io.ReaderAt) (string, error) {
	h := sha256.New()
	if _, err := io.CopyN(h, io.NewSectionReader(r, 0, diskBytes), diskBytes); err != nil {
		return "", err
	}
	return fmt.Sprintf("%x", h.Sum(nil)), nil
}

type fsObservation struct {
	Label      string `json:"label"`
	UUID       string `json:"uuid"`
	Start      uint32 `json:"start_sector"`
	Sectors    uint32 `json:"sectors"`
	Blocks     uint32 `json:"blocks_4096"`
	Reserved   uint32 `json:"reserved_blocks"`
	Free       uint32 `json:"free_blocks"`
	Inodes     uint32 `json:"inodes"`
	FreeInodes uint32 `json:"free_inodes"`
	Clean      bool   `json:"clean"`
}

func readSuper(r io.ReaderAt, p partition) (fsObservation, error) {
	var o fsObservation
	s, err := readAt(r, int64(p.start)*sectorSize+1024, 1024)
	if err != nil {
		return o, err
	}
	// ext4 stores its uncomplemented CRC32C over the preceding 1020 bytes.
	if le.Uint16(s[56:]) != 0xef53 || le.Uint16(s[58:]) != 1 || le.Uint32(s[96:])&4 != 0 ||
		le.Uint32(s[100:])&0x400 == 0 || s[0x175] != 1 ||
		^crc32.Checksum(s[:1020], crc32.MakeTable(crc32.Castagnoli)) != le.Uint32(s[1020:]) {
		return o, fmt.Errorf("%s: ext4 magic, clean state, recovery or checksum", p.label)
	}
	if le.Uint32(s[24:]) != 2 || le.Uint32(s[28:]) != 2 || le.Uint16(s[88:]) != 256 ||
		!allZero(s[336:348]) || uuidText(s[104:120]) != p.fsUUID ||
		!bytes.Equal(s[120:136], append([]byte(p.label), make([]byte, 16-len(p.label))...)) {
		return o, fmt.Errorf("%s: ext4 geometry or identity", p.label)
	}
	o = fsObservation{
		Label: p.label, UUID: p.fsUUID, Start: p.start, Sectors: p.sectors,
		Blocks: le.Uint32(s[4:]), Reserved: le.Uint32(s[8:]), Free: le.Uint32(s[12:]),
		Inodes: le.Uint32(s), FreeInodes: le.Uint32(s[16:]), Clean: true,
	}
	if o.Blocks != p.sectors/8 || o.Reserved != 0 || o.Free > o.Blocks || o.Inodes != p.inodes || o.FreeInodes == 0 || o.FreeInodes > o.Inodes {
		return o, fmt.Errorf("%s: block or inode counts", p.label)
	}
	if p.label == "records" && o.Free < 32768 {
		return o, fmt.Errorf("record volume has fewer than 32,768 free blocks")
	}
	return o, nil
}

const diskID = "raxc-g0-sample-v1"
const frameFormat = "radishaxiom-private-g0-storage-v1"

var bootPattern = regexp.MustCompile(`^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`)

type receipt struct {
	Format   string `json:"format"`
	Role     string `json:"role"`
	Boot     string `json:"boot_id"`
	Device   string `json:"disk_id"`
	ReadOnly bool   `json:"read_only"`
	SHA256   string `json:"disk_sha256,omitempty"`
	Result   any    `json:"result,omitempty"`
	Error    string `json:"error,omitempty"`
}

type mountedFS struct {
	fsObservation
	Available       uint64 `json:"statfs_available_blocks"`
	AvailableInodes uint64 `json:"statfs_free_inodes"`
	MountReadOnly   bool   `json:"mount_read_only"`
}
