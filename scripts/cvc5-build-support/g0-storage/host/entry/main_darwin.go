//go:build darwin && arm64

package main

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"time"
)

// Set by the builder from the exact worker bytes.
var prepareVM, readVM string

// Nonempty only in the separate fresh-disk preparation entry.
var prepareForBlockBatch string

const (
	boot        = base + "/boot/"
	records     = base + "/records/"
	stageDisk   = base + "/staging/work.raw"
	sealedDisk  = base + "/sealed/work.raw"
	pendingDisk = base + "/sealed/work.pending"
)

func verifyInstallation(role string) error {
	path, err := os.Executable()
	if err != nil {
		return err
	}
	if os.Getuid() != 0 || os.Geteuid() != 0 || path != base+"/entry/storage-once" || !dedicatedAccount() {
		return fmt.Errorf("expected installed root entry and dedicated non-admin account")
	}
	build, err := syscall.Sysctl("kern.osversion")
	if err != nil || build != "26A434" {
		return fmt.Errorf("unexpected host build: %q (%v)", build, err)
	}
	for _, path := range []string{"/", "/private", "/private/var", "/private/var/db",
		"/private/var/db/radishaxiom", filepath.Dir(base), base, base + "/boot", base + "/records", base + "/staging", base + "/sealed", base + "/entry"} {
		mode := os.ModeDir | 0755
		switch path {
		case base + "/records", base + "/staging", base + "/sealed":
			mode = os.ModeDir | 0711
		case base + "/entry":
			mode = os.ModeDir | 0700
		}
		f, err := protected(path, mode, 0)
		if err != nil {
			return err
		}
		f.Close()
	}
	self, err := protected(path, 0500, 0)
	if err != nil {
		return err
	}
	self.Close()
	if err := checkPin("Image", "a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17", 0444, 36306944); err != nil {
		return err
	}
	if !blockRole(role) {
		if err := checkPin("storage-inspect", "5f431adc791816680b3829bc73547a4d8f7b5de503acbabc2b842f8b53460b95", 0555, 3644096); err != nil {
			return err
		}
	}
	var archive, worker string
	var size int64
	switch role {
	case "prepare":
		archive, worker, size = "d8704df0674fde4cc73e98c287a8cf842b18b57df7c038840e3b327c0ad9563e", prepareVM, 3267482
	case "read":
		archive, worker, size = "8a3c07386dc5f336b6d48f2a105d12b1e4b183e18d7d3d838c098ac92ead33de", readVM, 2544004
	case "block-write":
		archive, worker, size = blockWriteArchive, blockWriteVM, blockArchiveLimit
	case "block-read":
		archive, worker, size = blockReadArchive, blockReadVM, blockArchiveLimit
	}
	if err := checkPin(role+".cpio.gz", archive, 0444, size); err != nil {
		return err
	}
	return checkPin("vm-"+role, worker, 0555, 1<<20)
}

func checkPin(name, expected string, mode os.FileMode, limit int64) error {
	f, err := protected(boot+name, mode, 0)
	if err != nil {
		return err
	}
	defer f.Close()
	h := sha256.New()
	n, err := io.Copy(h, io.LimitReader(f, limit+1))
	if err != nil {
		return err
	}
	if n > limit || hex.EncodeToString(h.Sum(nil)) != expected {
		return fmt.Errorf("%s digest or size mismatch", name)
	}
	return nil
}

func sharedFile(path string) (*os.File, error) {
	f, err := create(path, 0600)
	if err != nil {
		return nil, err
	}
	if err = f.Chown(0, dedicated); err == nil {
		err = f.Chmod(0440)
	}
	if err != nil {
		f.Close()
		return nil, err
	}
	return f, nil // Only the creating supervisor retains a writable descriptor.
}

type boundedFile struct {
	file *os.File
	left int
}

func (b *boundedFile) Write(p []byte) (int, error) {
	n, err := b.file.Write(p[:min(len(p), b.left)])
	b.left -= n
	if err == nil && n != len(p) {
		err = fmt.Errorf("output limit: %s", b.file.Name())
	}
	return n, err
}

func record(name string, data any) error {
	return recordFile(name, func(w io.Writer) error { return json.NewEncoder(w).Encode(data) })
}

func recordFile(name string, write func(io.Writer) error) error {
	file, err := create(records+name+".pending", 0400)
	if err != nil {
		return err
	}
	defer file.Close()
	if err := write(file); err != nil {
		return err
	}
	if err := file.Sync(); err != nil {
		return err
	}
	return publish(file.Name(), records+name)
}

type exitRecord struct {
	PID   int    `json:"pid"`
	Exit  int    `json:"exit_code"`
	Error string `json:"error,omitempty"`
}

func serialLimit(role string) int {
	if blockRole(role) {
		return 16 << 10
	}
	return 8 << 10
}

// Only these callers select an executable and its arguments. Guest data stays in files.
func child(ctx context.Context, label, executable string, args []string, ticket *os.File, timeout time.Duration) error {
	frame := records + label + ".out"
	out, err := sharedFile(frame)
	if err != nil {
		return err
	}
	defer out.Close()
	diag, err := create(records+label+".log", 0400)
	if err != nil {
		return err
	}
	defer diag.Close()
	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, boot+executable, args...)
	cmd.Dir, cmd.Env = "/", []string{"PATH=/usr/bin:/bin", "LC_ALL=C"}
	cmd.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: dedicated, Gid: dedicated, Groups: []uint32{dedicated}}}
	if ticket != nil {
		cmd.Stdin = ticket
	}
	cmd.Stdout, cmd.Stderr = &boundedFile{out, serialLimit(label)}, &boundedFile{diag, 8192}
	cmd.WaitDelay = time.Second
	runErr := cmd.Run()
	if err = out.Sync(); err != nil {
		return err
	}
	if err = diag.Sync(); err != nil {
		return err
	}
	result := exitRecord{Exit: -1}
	if cmd.ProcessState != nil {
		result.PID, result.Exit = cmd.ProcessState.Pid(), cmd.ProcessState.ExitCode()
	}
	if runErr != nil {
		result.Error = runErr.Error()
	}
	if err := record(label+".exit", result); err != nil {
		return err
	}
	if runErr != nil {
		return fmt.Errorf("%s: %w", label, runErr)
	}
	return nil
}

func prepare(ctx context.Context, ticket *os.File) error {
	// All storage for this experiment must be on the same filesystem.
	var space syscall.Statfs_t
	if err := syscall.Statfs(base, &space); err != nil {
		return err
	}
	if space.Bavail*uint64(space.Bsize) < 2*diskBytes+(1<<20) {
		return fmt.Errorf("insufficient space for both images and receipts")
	}
	for _, path := range []string{base + "/staging", base + "/sealed"} {
		var target syscall.Statfs_t
		if err := syscall.Statfs(path, &target); err != nil {
			return err
		}
		if target.Fsid != space.Fsid {
			return fmt.Errorf("different storage filesystem at %s", path)
		}
		entries, err := os.ReadDir(path)
		if err != nil {
			return err
		}
		if len(entries) != 0 {
			return fmt.Errorf("expected empty directory: %s", path)
		}
	}
	disk, err := create(stageDisk, 0600)
	if err != nil {
		return err
	}
	defer disk.Close()
	// Dense writes, never truncate a pre-existing object or create another image.
	zero := make([]byte, 1<<20)
	for written := 0; written < diskBytes; written += len(zero) {
		if _, err := disk.Write(zero); err != nil {
			return err
		}
	}
	if err = disk.Sync(); err != nil {
		return err
	}
	initial, err := diskStat(disk, diskBytes, fullAllocation)
	if err != nil {
		return err
	}
	if err = disk.Chown(0, dedicated); err != nil {
		return err
	}
	if err = disk.Chmod(0660); err != nil {
		return err
	}
	fixed, err := protected(stageDisk, 0660, dedicated)
	if err != nil {
		return err
	}
	defer fixed.Close()
	if err = disk.Close(); err != nil {
		return err
	}
	runErr := child(ctx, "prepare", "vm-prepare", nil, ticket, 95*time.Second)
	if err := errors.Join(runErr, fixed.Chmod(0440)); err != nil {
		return err
	}
	readOnly, err := protected(stageDisk, 0440, dedicated)
	if err != nil {
		return err
	}
	defer readOnly.Close()
	current, err := diskStat(readOnly, diskBytes, postExitAllocation)
	if err != nil {
		return err
	}
	if current.Dev != initial.Dev || current.Ino != initial.Ino {
		return fmt.Errorf("staging inode changed since writable handoff")
	}
	if err := child(ctx, "prepare-inspect", "storage-inspect", []string{stageDisk, records + "prepare.out"}, nil, 30*time.Second); err != nil {
		return err
	}
	dst, err := sharedFile(pendingDisk)
	if err != nil {
		return err
	}
	source, err := writePending(readOnly, dst, diskBytes)
	if err != nil {
		return err
	}
	if err := confirmInspection("prepare-inspect", source); err != nil {
		return err
	}
	file, err := protected(pendingDisk, 0440, dedicated)
	if err != nil {
		return err
	}
	defer file.Close()
	sealed, err := image(file, nil, diskBytes, fullAllocation)
	if err != nil {
		return err
	}
	h := handoff{source, sealed}
	if err := h.validate(diskBytes); err != nil {
		return err
	}
	if err := child(ctx, "sealed-inspect", "storage-inspect", []string{pendingDisk, records + "prepare.out"}, nil, 30*time.Second); err != nil {
		return err
	}
	if err := confirmInspection("sealed-inspect", sealed); err != nil {
		return err
	}
	if err := publish(pendingDisk, sealedDisk); err != nil {
		return err
	}
	return record("prepare.ok", h)
}

// The pinned inspector checked GPT, both ext4 superblocks and the canonical
// guest frame. Bind its file identity and digest to the bytes the supervisor saw.
func confirmInspection(label string, want imageID) error {
	f, err := protected(records+label+".out", 0440, dedicated)
	if err != nil {
		return err
	}
	defer f.Close()
	if err := matchInspection(f, want); err != nil {
		return fmt.Errorf("%s: %w", label, err)
	}
	return nil
}

func matchInspection(r io.Reader, want imageID) error {
	raw, err := io.ReadAll(io.LimitReader(r, 8193))
	if err != nil {
		return err
	}
	if len(raw) > 8192 {
		return fmt.Errorf("oversize disk inspection")
	}
	var report struct {
		Device    int32  `json:"host_device"`
		Inode     uint64 `json:"host_inode"`
		Bytes     int64  `json:"bytes"`
		Allocated int64  `json:"allocated_bytes"`
		SHA       string `json:"disk_sha256"`
	}
	if err := json.Unmarshal(raw, &report); err != nil {
		return err
	}
	if (imageID{report.Device, report.Inode, report.Bytes, report.Allocated, report.SHA}) != want {
		return fmt.Errorf("inspector and supervisor observed different disk identities")
	}
	return nil
}

type handoff struct {
	Source imageID `json:"staging"`
	Sealed imageID `json:"sealed"`
}

func (h handoff) validate(size int64) error {
	src, dst := h.Source, h.Sealed
	digest, err := hex.DecodeString(src.SHA)
	if err != nil || len(digest) != sha256.Size || hex.EncodeToString(digest) != src.SHA || src.SHA != dst.SHA {
		return fmt.Errorf("invalid or mismatched handoff digest")
	}
	if src.Device == 0 || src.Device != dst.Device || src.Inode == 0 || dst.Inode == 0 || src.Inode == dst.Inode {
		return fmt.Errorf("handoff requires distinct inodes on the same device")
	}
	if src.Bytes != size || dst.Bytes != size || !postExitAllocation.accepts(src.Allocated, size) ||
		!fullAllocation.accepts(dst.Allocated, size) {
		return fmt.Errorf("handoff size or allocation outside stage requirements")
	}
	return nil
}

func finishedAttempt(ticket *os.File, directory, role string) error {
	if err := syscall.Flock(int(ticket.Fd()), syscall.LOCK_SH|syscall.LOCK_NB); err != nil {
		return fmt.Errorf("%s still active: %w", role, err)
	}
	for _, name := range []string{role + ".failed", role + ".failed.pending"} {
		_, err := os.Lstat(filepath.Join(directory, name))
		if err == nil {
			return fmt.Errorf("%s failed; preserve batch", role)
		}
		if !os.IsNotExist(err) {
			return err
		}
	}
	return nil
}

func readHandoff() (imageID, error) {
	var h handoff
	ticket, err := protected(records+"prepare.attempt", 0400, 0)
	if err != nil {
		return h.Sealed, err
	}
	defer ticket.Close()
	if err := finishedAttempt(ticket, records, "prepare"); err != nil {
		return h.Sealed, err
	}
	f, err := protected(records+"prepare.ok", 0400, 0)
	if err != nil {
		return h.Sealed, err
	}
	defer f.Close()
	raw, err := io.ReadAll(io.LimitReader(f, 1025))
	if err != nil {
		return h.Sealed, err
	}
	if len(raw) > 1024 {
		return h.Sealed, fmt.Errorf("oversize handoff")
	}
	if err = json.Unmarshal(raw, &h); err != nil {
		return h.Sealed, err
	}
	if err := h.validate(diskBytes); err != nil {
		return h.Sealed, err
	}
	return h.Sealed, nil
}

func requireSealed(want imageID) error {
	_, err := matchSealed(want)
	return err
}

func matchSealed(want imageID) (imageID, error) {
	got, err := readDisk(sealedDisk, fullAllocation)
	if err != nil {
		return imageID{}, err
	}
	if got != want {
		return imageID{}, fmt.Errorf("sealed inode, allocation or digest differs from handoff")
	}
	return got, nil
}

func checkStorageRegistration(role, root string) error {
	if prepareForBlockBatch == "" {
		return checkBlockRegistration(role, root)
	}
	if role != "prepare" || blockBatch != "" || blockWorkerSHA != "" || prepareForBlockBatch == blockSegmentedBatch ||
		!blockBatchPattern.MatchString(prepareForBlockBatch) ||
		filepath.Base(root) != prepareForBlockBatch+"-prepare" || !blockSHA.MatchString(prepareVM) {
		return fmt.Errorf("fresh disk entry requires its fixed preparation role, batch and worker")
	}
	return nil
}

func run(role string) (outcome error) {
	if err := checkStorageRegistration(role, base); err != nil {
		return err
	}
	if err := verifyInstallation(role); err != nil {
		return err
	}
	if err := restrictInheritedFiles(); err != nil {
		return err
	}
	var expected imageID
	var written blockHandoff
	var err error
	if role == "read" {
		if expected, err = readHandoff(); err != nil {
			return err
		}
	}
	if role == "block-read" {
		if written, err = readBlockHandoff(); err != nil {
			return err
		}
	}
	ticket, err := claim(records + role + ".attempt")
	if err != nil {
		return err
	}
	defer ticket.Close()
	defer func() {
		if outcome != nil {
			if err := record(role+".failed", map[string]string{"error": outcome.Error()}); err != nil {
				outcome = fmt.Errorf("%w (failure receipt: %v)", outcome, err)
			}
		}
	}()
	ctx, cancel := context.WithTimeout(context.Background(), 210*time.Second)
	defer cancel()
	// File I/O as well as subprocesses must have an outer bound. Preserve partial files.
	timer := time.AfterFunc(211*time.Second, func() { os.Exit(124) })
	defer timer.Stop()
	switch role {
	case "prepare":
		return prepare(ctx, ticket)
	case "block-write":
		return writeBlock(ctx, ticket)
	case "block-read":
		return readBlock(ctx, ticket, written)
	}
	if err := requireSealed(expected); err != nil {
		return err
	}
	if err := child(ctx, "read", "vm-read", nil, ticket, 95*time.Second); err != nil {
		return err
	}
	if err := child(ctx, "read-inspect", "storage-inspect", []string{sealedDisk, records + "prepare.out", records + "read.out"}, nil, 30*time.Second); err != nil {
		return err
	}
	if err := confirmInspection("read-inspect", expected); err != nil {
		return err
	}
	if err := requireSealed(expected); err != nil {
		return err
	}
	return record("read.ok", expected)
}

func main() {
	if len(os.Args) != 2 || (os.Args[1] != "prepare" && os.Args[1] != "read" && !blockRole(os.Args[1])) {
		message := "expected exactly prepare or read"
		if prepareForBlockBatch != "" {
			message = "expected exactly prepare"
		}
		if blockBatch != "" {
			message = "expected exactly block-write or block-read"
		}
		fmt.Fprintln(os.Stderr, message)
		os.Exit(2)
	}
	syscall.Umask(0077)
	if err := run(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
