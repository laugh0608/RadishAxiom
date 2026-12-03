//go:build linux && arm64 && !g0blockworker

package main

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

const blkROGet = 0x125e
const blkSectorSize = 0x1268
const blkSize64 = 0x80081272
const oneWay = "org.radishaxiom.ax-b01.g0.storage"

var portPattern = regexp.MustCompile(`^vport[0-9]{1,5}p[0-9]{1,5}$`)

func textFile(name string) (string, error) {
	f, err := os.Open(name)
	if err != nil {
		return "", err
	}
	defer f.Close()
	b, err := io.ReadAll(io.LimitReader(f, 257))
	if err != nil {
		return "", err
	}
	if len(b) > 256 {
		return "", fmt.Errorf("oversize %s", name)
	}
	return strings.TrimSuffix(string(b), "\n"), nil
}

func waitPath(ctx context.Context, name string) error {
	for {
		if _, err := os.Stat(name); err == nil {
			return nil
		} else if !os.IsNotExist(err) {
			return err
		}
		select {
		case <-ctx.Done():
			return fmt.Errorf("waiting for %s: %w", name, ctx.Err())
		case <-time.After(20 * time.Millisecond):
		}
	}
}

func node(name, devFile string, flags int, kind uint32) (*os.File, error) {
	fd, err := syscall.Open("/dev/"+name, flags|syscall.O_CLOEXEC|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0)
	if err != nil {
		return nil, err
	}
	f := os.NewFile(uintptr(fd), name)
	var st syscall.Stat_t
	if err = syscall.Fstat(fd, &st); err != nil {
		f.Close()
		return nil, err
	}
	major := (st.Rdev>>8)&0xfff | (st.Rdev>>32)&0xfffff000
	minor := st.Rdev&0xff | (st.Rdev>>12)&0xffffff00
	declared, err := textFile(devFile)
	if err != nil || st.Mode&syscall.S_IFMT != kind || declared != fmt.Sprintf("%d:%d", major, minor) {
		f.Close()
		return nil, fmt.Errorf("%s: kernel device identity, sysfs %q (%v)", name, declared, err)
	}
	return f, nil
}

func deviceGeometry(f *os.File, size uint64, ro uint32) error {
	var bytes uint64
	var sector, readonly uint32
	for _, q := range []struct {
		nr    uintptr
		value unsafe.Pointer
	}{
		{blkSize64, unsafe.Pointer(&bytes)}, {blkSectorSize, unsafe.Pointer(&sector)}, {blkROGet, unsafe.Pointer(&readonly)},
	} {
		_, _, errno := syscall.Syscall(syscall.SYS_IOCTL, f.Fd(), q.nr, uintptr(q.value))
		if errno != 0 {
			return errno
		}
	}
	if bytes != size || sector != 512 || readonly != ro {
		return fmt.Errorf("%s: bytes=%d sector=%d readonly=%d", f.Name(), bytes, sector, readonly)
	}
	return nil
}

func loadModule(name string) error {
	f, err := os.Open("/" + name + ".ko")
	if err != nil {
		return err
	}
	defer f.Close()
	empty := [1]byte{}
	_, _, errno := syscall.Syscall(syscall.SYS_FINIT_MODULE, f.Fd(), uintptr(unsafe.Pointer(&empty[0])), 0)
	if errno != 0 {
		return fmt.Errorf("load %s: %w", name, errno)
	}
	return nil
}

func openPort(ctx context.Context) (*os.File, error) {
	for {
		ports, err := os.ReadDir("/sys/class/virtio-ports")
		if err != nil && !os.IsNotExist(err) {
			return nil, err
		}
		if len(ports) > 1 {
			return nil, fmt.Errorf("unexpected additional serial port")
		}
		if len(ports) == 1 {
			n := ports[0].Name()
			if !portPattern.MatchString(n) {
				return nil, fmt.Errorf("unexpected port device")
			}
			name, err := textFile(filepath.Join("/sys/class/virtio-ports", n, "name"))
			if err != nil {
				return nil, err
			}
			if name != oneWay {
				return nil, fmt.Errorf("wrong serial port: %s", name)
			}
			if err := waitPath(ctx, "/dev/"+n); err != nil {
				return nil, err
			}
			return node(n, "/sys/class/virtio-ports/"+n+"/dev", syscall.O_WRONLY, syscall.S_IFCHR)
		}
		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-time.After(20 * time.Millisecond):
		}
	}
}

func partitionDevice(ctx context.Context, i int) (*os.File, error) {
	name := fmt.Sprintf("vda%d", i+1)
	base := "/sys/block/vda/" + name
	if err := waitPath(ctx, base+"/dev"); err != nil {
		return nil, err
	}
	if err := waitPath(ctx, "/dev/"+name); err != nil {
		return nil, err
	}
	for key, want := range map[string]uint32{"partition": uint32(i + 1), "start": partitions[i].start, "size": partitions[i].sectors} {
		got, err := textFile(base + "/" + key)
		if err != nil || got != fmt.Sprint(want) {
			return nil, fmt.Errorf("%s %s: %q (%v)", name, key, got, err)
		}
	}
	f, err := node(name, base+"/dev", syscall.O_RDONLY, syscall.S_IFBLK)
	if err != nil {
		return nil, err
	}
	if err = deviceGeometry(f, uint64(partitions[i].sectors)*sectorSize, expectedRO); err != nil {
		f.Close()
		return nil, err
	}
	return f, nil
}

func run(ctx context.Context) error {
	if os.Getpid() != 1 || os.Geteuid() != 0 || len(os.Args) != 1 {
		return fmt.Errorf("requires fixed PID 1 entry")
	}
	for _, m := range []struct{ typ, path string }{{"proc", "/proc"}, {"sysfs", "/sys"}, {"devtmpfs", "/dev"}} {
		flags := uintptr(syscall.MS_RDONLY | syscall.MS_NOSUID | syscall.MS_NOEXEC)
		if m.typ != "devtmpfs" {
			flags |= syscall.MS_NODEV
		}
		if err := syscall.Mount(m.typ, m.path, m.typ, flags, ""); err != nil {
			return fmt.Errorf("mount %s: %w", m.path, err)
		}
	}
	release, err := textFile("/proc/sys/kernel/osrelease")
	if err != nil || release != "6.18.60-0-virt" {
		return fmt.Errorf("kernel %q (%v)", release, err)
	}
	if err := loadModule("virtio_mmio"); err != nil {
		return err
	}
	port, err := openPort(ctx)
	if err != nil {
		return err
	}
	defer port.Close()
	id, err := textFile("/proc/sys/kernel/random/boot_id")
	if err != nil || !bootPattern.MatchString(id) || id == "00000000-0000-0000-0000-000000000000" {
		return fmt.Errorf("boot ID %q (%v)", id, err)
	}
	row := receipt{Format: frameFormat, Role: role, Boot: id}
	disk, err := openFixture(ctx)
	if err == nil {
		row.Device = diskID
		row.ReadOnly = expectedRO == 1
		row.Result, err = operate(ctx, disk, id)
		if err == nil {
			row.SHA256, err = diskDigest(disk)
		}
		if closeErr := disk.Close(); err == nil {
			err = closeErr
		}
	}
	if err != nil {
		row.Error = err.Error()
		if role != "block-write" {
			row.Result = nil
		}
	}
	raw, encErr := json.Marshal(row)
	if encErr != nil {
		return encErr
	}
	if len(raw) >= serialFrameLimit {
		return fmt.Errorf("serial frame limit")
	}
	b := append(raw, '\n')
	if n, e := port.Write(b); e != nil || n != len(b) {
		return fmt.Errorf("serial write %d/%d: %v", n, len(b), e)
	}
	return err
}

func openFixture(ctx context.Context) (*os.File, error) {
	if err := loadModule("virtio_blk"); err != nil {
		return nil, err
	}
	if err := waitPath(ctx, "/sys/block/vda/serial"); err != nil {
		return nil, err
	}
	id, err := textFile("/sys/block/vda/serial")
	if err != nil || id != diskID {
		return nil, fmt.Errorf("wrong virtio disk serial %q (%v)", id, err)
	}
	if err := waitPath(ctx, "/dev/vda"); err != nil {
		return nil, err
	}
	f, err := node("vda", "/sys/block/vda/dev", syscall.O_RDONLY, syscall.S_IFBLK)
	if err != nil {
		return nil, err
	}
	if err := deviceGeometry(f, diskBytes, expectedRO); err != nil {
		f.Close()
		return nil, err
	}
	return f, nil
}

func flushFixtureCache(disk *os.File) error {
	syscall.Sync()
	const blkFlsBuf = 0x1261
	if _, _, errno := syscall.Syscall(syscall.SYS_IOCTL, disk.Fd(), blkFlsBuf, 0); errno != 0 {
		return fmt.Errorf("refresh fixture device cache: %w", errno)
	}
	return nil
}

func main() {
	duration := 60 * time.Second
	if role == "block-write" {
		duration = 90 * time.Second
	}
	ctx, cancel := context.WithTimeout(context.Background(), duration)
	err := run(ctx)
	cancel()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
	}
	if os.Getpid() != 1 {
		return
	}
	syscall.Sync()
	_ = syscall.Reboot(syscall.LINUX_REBOOT_CMD_POWER_OFF)
	for {
		time.Sleep(time.Hour)
	}
}
