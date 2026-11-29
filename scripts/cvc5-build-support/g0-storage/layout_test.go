package main

import (
	"encoding/hex"
	"hash/crc32"
	"io"
	"testing"
)

// Only the seven metadata locations are represented. No image or device is created.
type metadata map[int64][]byte

func (m metadata) ReadAt(b []byte, off int64) (int, error) {
	d, ok := m[off]
	if !ok || len(d) != len(b) {
		return 0, io.ErrUnexpectedEOF
	}
	return copy(b, d), nil
}
func rawHex(s string) []byte {
	b, err := hex.DecodeString(s)
	if err != nil {
		panic(err)
	}
	return b
}
func putGPTChecksum(h, table []byte) {
	le.PutUint32(h[88:], crc32.ChecksumIEEE(table))
	clear(h[16:20])
	le.PutUint32(h[16:], crc32.ChecksumIEEE(h[:92]))
}
func superChecksum(s []byte) {
	var c uint32 = 0xffffffff
	for _, b := range s[:1020] {
		c ^= uint32(b)
		for i := 0; i < 8; i++ {
			if c&1 == 1 {
				c = (c >> 1) ^ 0x82f63b78
			} else {
				c >>= 1
			}
		}
	}
	le.PutUint32(s[1020:], c)
}
func example() metadata {
	m := metadata{}
	mbr := make([]byte, 512)
	mbr[450] = 0xee
	le.PutUint32(mbr[454:], 1)
	le.PutUint32(mbr[458:], 524287)
	mbr[510] = 0x55
	mbr[511] = 0xaa
	m[0] = mbr
	table := make([]byte, 16384)
	cases := []struct {
		name, partID, fsID           string
		start, sectors, inodes, free uint32
	}{
		{"work", "9a8dae289f0fa65a9dbe9c9bffe92038", "a2b93e7a8c405deb9f88bfc944091a04", 2048, 131072, 4096, 13500},
		{"records", "c61edfd24b07fa52918757ac7045b6d9", "c9d9c92d5fd1517994f1560c4f2e5c91", 133120, 389120, 12160, 40000},
	}
	for i, row := range cases {
		e := table[i*128 : (i+1)*128]
		copy(e, rawHex("af3dc60f838472478e793d69d8477de4"))
		copy(e[16:], rawHex(row.partID))
		le.PutUint64(e[32:], uint64(row.start))
		le.PutUint64(e[40:], uint64(row.start+row.sectors-1))
		for j, c := range row.name {
			e[56+2*j] = byte(c)
		}
		s := make([]byte, 1024)
		le.PutUint32(s, row.inodes)
		le.PutUint32(s[4:], row.sectors/8)
		le.PutUint32(s[12:], row.free)
		le.PutUint32(s[16:], row.inodes-11)
		le.PutUint32(s[24:], 2)
		le.PutUint32(s[28:], 2)
		le.PutUint16(s[56:], 0xef53)
		le.PutUint16(s[58:], 1)
		le.PutUint16(s[88:], 256)
		le.PutUint32(s[100:], 0x400)
		s[0x175] = 1
		copy(s[104:], rawHex(row.fsID))
		copy(s[120:], row.name)
		superChecksum(s)
		m[int64(row.start)*512+1024] = s
	}
	for _, r := range [][3]int64{{1, 524287, 2}, {524287, 1, 524255}} {
		h := make([]byte, 512)
		copy(h, "EFI PART")
		le.PutUint32(h[8:], 65536)
		le.PutUint32(h[12:], 92)
		le.PutUint64(h[24:], uint64(r[0]))
		le.PutUint64(h[32:], uint64(r[1]))
		le.PutUint64(h[40:], 2048)
		le.PutUint64(h[48:], 524254)
		copy(h[56:], rawHex("5b79e7760c8d7d5e9a7487526d8bd03e"))
		le.PutUint64(h[72:], uint64(r[2]))
		le.PutUint32(h[80:], 128)
		le.PutUint32(h[84:], 128)
		putGPTChecksum(h, table)
		m[r[0]*512] = h
		m[r[2]*512] = append([]byte(nil), table...)
	}
	return m
}
func TestGPT(t *testing.T) {
	if err := checkGPT(example()); err != nil {
		t.Fatal(err)
	}
	cases := map[string]func(metadata){
		"hybrid MBR":       func(m metadata) { m[0][466] = 0x83 },
		"header CRC":       func(m metadata) { m[512][16] ^= 1 },
		"array CRC":        func(m metadata) { m[1024][56] ^= 1 },
		"missing backup":   func(m metadata) { delete(m, 524287*512) },
		"divergent backup": func(m metadata) { a := m[524255*512]; a[16] ^= 1; putGPTChecksum(m[524287*512], a) },
		"matching extra partition": func(m metadata) {
			for _, s := range [][2]int64{{1, 2}, {524287, 524255}} {
				a := m[s[1]*512]
				a[256] = 1
				putGPTChecksum(m[s[0]*512], a)
			}
		},
		"same copies wrong boundary": func(m metadata) {
			for _, s := range [][2]int64{{1, 2}, {524287, 524255}} {
				a := m[s[1]*512]
				a[32] ^= 1
				putGPTChecksum(m[s[0]*512], a)
			}
		},
	}
	for name, change := range cases {
		t.Run(name, func(t *testing.T) {
			m := example()
			change(m)
			if checkGPT(m) == nil {
				t.Fatal("accepted invalid table")
			}
		})
	}
}
func TestSuper(t *testing.T) {
	for _, p := range partitions {
		if _, err := readSuper(example(), p); err != nil {
			t.Fatal(err)
		}
	}
	for name, change := range map[string]func([]byte){
		"dirty":                    func(s []byte) { s[58] = 0 },
		"journal needs recovery":   func(s []byte) { s[96] |= 4 },
		"overflowing block count":  func(s []byte) { s[336] = 1 },
		"wrong UUID":               func(s []byte) { s[104] ^= 1 },
		"insufficient free blocks": func(s []byte) { le.PutUint32(s[12:], 32767) },
		"too many inodes":          func(s []byte) { le.PutUint32(s[16:], 50000) },
		"wrong block size":         func(s []byte) { s[24] = 1 },
	} {
		t.Run(name, func(t *testing.T) {
			m := example()
			s := m[133120*512+1024]
			change(s)
			superChecksum(s)
			if _, err := readSuper(m, partitions[1]); err == nil {
				t.Fatal("accepted bad superblock")
			}
		})
	}
	t.Run("checksum", func(t *testing.T) {
		m := example()
		m[133120*512+1024][1023] ^= 1
		if _, err := readSuper(m, partitions[1]); err == nil {
			t.Fatal("accepted bad checksum")
		}
	})
}
