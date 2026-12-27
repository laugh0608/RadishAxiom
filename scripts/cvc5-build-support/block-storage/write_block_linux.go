//go:build linux && arm64 && g0blockwrite && !g0prepare && !g0read && !g0blockread && !g0blockworker

package main

import (
	"context"
	"crypto/sha256"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"regexp"
	"runtime"
	"strconv"
	"syscall"
	"time"
	"unsafe"
)

const role = "block-write"
const expectedRO = 0
const serialFrameLimit = blockReadFrameLimit
const blockWorkerPath = "/block-worker"

// Per-case inputs supplied by the offline build. Empty defaults deny writes.
var blockWriteBatch, blockWriteInputSHA, blockWriteWorkerSHA string

var blockWriteBatchPattern = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,47}$`)

func admitBlockWrite(disk *os.File) error {
	if !blockWriteBatchPattern.MatchString(blockWriteBatch) || !blockWriteDigestPattern.MatchString(blockWriteInputSHA) ||
		!blockWriteDigestPattern.MatchString(blockWriteWorkerSHA) {
		return fmt.Errorf("missing fixed block-write batch, input disk or worker digest")
	}
	if err := checkGPT(disk); err != nil {
		return err
	}
	for _, part := range partitions {
		if _, err := readSuper(disk, part); err != nil {
			return err
		}
	}
	digest, err := diskDigest(disk)
	if err != nil || digest != blockWriteInputSHA {
		return errors.Join(fmt.Errorf("block-write input disk does not match its pin"), err)
	}
	fd, err := syscall.Open(blockWorkerPath, syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK|syscall.O_CLOEXEC, 0)
	if err != nil {
		return fmt.Errorf("open pinned worker: %w", err)
	}
	worker := os.NewFile(uintptr(fd), blockWorkerPath)
	defer worker.Close()
	const workerLimit = 8 << 20
	var st syscall.Stat_t
	if err := syscall.Fstat(fd, &st); err != nil {
		return err
	}
	if st.Mode != syscall.S_IFREG|0o555 || st.Uid != 0 || st.Gid != 0 || st.Nlink != 1 || st.Size < 1 || st.Size > workerLimit {
		return fmt.Errorf("invalid pinned worker file identity or length")
	}
	h := sha256.New()
	n, err := io.Copy(h, io.LimitReader(worker, workerLimit+1))
	if err != nil || n != st.Size || fmt.Sprintf("%x", h.Sum(nil)) != blockWriteWorkerSHA {
		return errors.Join(fmt.Errorf("block worker does not match its pin"), err)
	}
	return nil
}

type blockWriteMount struct {
	path      string
	directory *os.File
	device    uint64
	devNumber string
	layout    partition
}

func mountBlockWrite(ctx context.Context, i int, path string) (blockWriteMount, error) {
	var mount blockWriteMount
	if err := blockContextError(ctx); err != nil {
		return mount, err
	}
	f, err := partitionDevice(ctx, i)
	if err != nil {
		return mount, err
	}
	defer f.Close()
	var node syscall.Stat_t
	if err := syscall.Fstat(int(f.Fd()), &node); err != nil {
		return mount, err
	}
	dev, err := textFile("/sys/block/vda/" + f.Name() + "/dev")
	if err != nil {
		return mount, err
	}
	if err := os.Mkdir(path, 0o755); err != nil {
		return mount, err
	}
	flags := uintptr(syscall.MS_NODEV | syscall.MS_NOSUID | syscall.MS_NOEXEC | syscall.MS_NOATIME)
	if err := syscall.Mount("/dev/"+f.Name(), path, "ext4", flags, ""); err != nil {
		return mount, err
	}
	dir, err := os.Open(path)
	if err != nil {
		return mount, errors.Join(err, syscall.Unmount(path, 0))
	}
	mount = blockWriteMount{path, dir, uint64(node.Rdev), dev, partitions[i]}
	var st syscall.Stat_t
	if err := syscall.Fstat(int(dir.Fd()), &st); err != nil {
		return blockWriteMount{}, errors.Join(err, mount.close())
	}
	if st.Dev != mount.device || st.Mode&syscall.S_IFMT != syscall.S_IFDIR || st.Mode&0o022 != 0 || st.Uid != 0 || st.Gid != 0 {
		return blockWriteMount{}, errors.Join(fmt.Errorf("invalid %s mount root", path), mount.close())
	}
	return mount, nil
}

func (m blockWriteMount) close() error {
	return errors.Join(m.directory.Close(), syscall.Unmount(m.path, 0))
}

func (m blockWriteMount) counts() (blockWriteCounts, error) {
	var fs syscall.Statfs_t
	if err := syscall.Fstatfs(int(m.directory.Fd()), &fs); err != nil {
		return blockWriteCounts{}, err
	}
	if fs.Type != 0xef53 || fs.Flags&1 != 0 || fs.Bsize != blockWorkBytes || fs.Frsize != blockWorkBytes ||
		fs.Blocks > uint64(m.layout.sectors)*sectorSize/blockWorkBytes || fs.Bavail > fs.Bfree || fs.Bfree > fs.Blocks ||
		fs.Files != uint64(m.layout.inodes) || fs.Ffree > fs.Files {
		return blockWriteCounts{}, fmt.Errorf("invalid %s allocation counters", m.path)
	}
	return blockWriteCounts{blockWorkBytes, fs.Bavail, fs.Ffree}, nil
}

func createBlockWriteFile(dir *os.File, name string, device uint64) (*os.File, syscall.Stat_t, error) {
	var st syscall.Stat_t
	flags := syscall.O_WRONLY | syscall.O_NOFOLLOW | syscall.O_CLOEXEC | syscall.O_CREAT | syscall.O_EXCL
	fd, err := syscall.Openat(int(dir.Fd()), name, flags, 0o600)
	if err != nil {
		return nil, st, err
	}
	f := os.NewFile(uintptr(fd), name)
	if err := syscall.Fstat(fd, &st); err != nil {
		return nil, st, errors.Join(err, f.Close())
	}
	if st.Dev != device || st.Ino == 0 || st.Mode != syscall.S_IFREG|0o600 || st.Uid != 0 || st.Gid != 0 ||
		st.Nlink != 1 || st.Size != 0 || st.Blocks != 0 {
		return nil, st, errors.Join(fmt.Errorf("invalid exclusive file %s", name), f.Close())
	}
	return f, st, nil
}

type blockWorkerPipe struct {
	data     []byte
	limit    int
	overflow bool
}

func (p *blockWorkerPipe) Write(data []byte) (int, error) {
	n := min(len(data), p.limit-len(p.data))
	p.data = append(p.data, data[:n]...)
	p.overflow = p.overflow || n != len(data)
	return len(data), nil
}

func runRestrictedBlockWorker(ctx context.Context, file *os.File, st syscall.Stat_t, out *blockWriteResult) error {
	ctx, cancel := context.WithTimeout(ctx, blockWorkerDuration)
	defer cancel()
	cmd := exec.CommandContext(ctx, blockWorkerPath, strconv.FormatUint(st.Dev, 10), strconv.FormatUint(st.Ino, 10))
	cmd.Env = []string{"LANG=C"}
	cmd.ExtraFiles = []*os.File{file}
	cmd.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: blockWorkerID, Gid: blockWorkerID}}
	stdout, stderr := blockWorkerPipe{limit: blockWorkerLimit}, blockWorkerPipe{limit: 1024}
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	cmd.WaitDelay = time.Second
	// no_new_privs is per-thread and must be inherited across this fork.
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if _, _, errno := syscall.Syscall6(syscall.SYS_PRCTL, syscall.PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0, 0); errno != 0 {
		return fmt.Errorf("set no_new_privs for work process: %w", errno)
	}
	if err := blockContextError(ctx); err != nil {
		return fmt.Errorf("before starting block worker: %w", err)
	}
	err := cmd.Run()
	out.WorkerFrame, out.WorkerStderr = stdout.data, stderr.data
	if cmd.ProcessState != nil {
		code := cmd.ProcessState.ExitCode()
		out.WorkerExit, out.WorkerReaped = &code, true
	}
	waitErr := blockContextError(ctx)
	if stdout.overflow || stderr.overflow {
		return errors.Join(fmt.Errorf("worker pipe exceeded its capture limit"), waitErr, err)
	}
	var exit *exec.ExitError
	if waitErr != nil || !errors.As(err, &exit) || exit.ExitCode() != 2 {
		return errors.Join(fmt.Errorf("worker did not exit with the observation status"), waitErr, err)
	}
	return nil
}

func renameBlockReceiptExclusive(dirFD uintptr) error {
	old := []byte(blockReceiptPending + "\x00")
	final := []byte(blockReceiptFinal + "\x00")
	const renameNoReplace = 1
	if _, _, errno := syscall.Syscall6(syscall.SYS_RENAMEAT2, dirFD, uintptr(unsafe.Pointer(&old[0])),
		dirFD, uintptr(unsafe.Pointer(&final[0])), renameNoReplace, 0); errno != 0 {
		return errno
	}
	return nil
}

func runBlockWrite(ctx context.Context, boot string) (out blockWriteResult, err error) {
	work, err := mountBlockWrite(ctx, 0, blockWorkMount)
	if err != nil {
		return out, err
	}
	defer func() { err = errors.Join(err, work.close()) }()
	records, err := mountBlockWrite(ctx, 1, blockRecordsMount)
	if err != nil {
		return out, err
	}
	defer func() { err = errors.Join(err, records.close()) }()
	out.Work.UUID, out.Work.Device = work.layout.fsUUID, work.devNumber
	out.Records.UUID, out.Records.Device = records.layout.fsUUID, records.devNumber
	mountInfo, err := os.Open("/proc/self/mountinfo")
	if err != nil {
		return out, err
	}
	table, err := io.ReadAll(io.LimitReader(mountInfo, serialFrameLimit+1))
	if err := errors.Join(err, mountInfo.Close()); err != nil {
		return out, err
	}
	if len(table) > serialFrameLimit {
		return out, fmt.Errorf("mountinfo exceeded its fixture limit")
	}
	if err := checkBlockWriteMounts(string(table), work.devNumber, records.devNumber); err != nil {
		return out, err
	}
	out.WriteAliasAbsent = true
	workFile, st, err := createBlockWriteFile(work.directory, "allocation.bin", work.device)
	if err != nil {
		return out, err
	}
	defer func() { err = errors.Join(err, workFile.Close()) }()
	if err := syscall.Mkdirat(int(records.directory.Fd()), blockReceiptDir, 0o700); err != nil {
		return out, err
	}
	dirFD, err := syscall.Openat(int(records.directory.Fd()), blockReceiptDir,
		syscall.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_DIRECTORY|syscall.O_CLOEXEC, 0)
	if err != nil {
		return out, err
	}
	dir := os.NewFile(uintptr(dirFD), blockReceiptDir)
	defer func() { err = errors.Join(err, dir.Close()) }()
	var dirStat syscall.Stat_t
	if err := syscall.Fstat(dirFD, &dirStat); err != nil {
		return out, err
	}
	if dirStat.Dev != records.device || dirStat.Mode != syscall.S_IFDIR|0o700 || dirStat.Uid != 0 || dirStat.Gid != 0 {
		return out, fmt.Errorf("invalid private records directory")
	}
	if err := records.directory.Sync(); err != nil {
		return out, fmt.Errorf("sync private records directory entry: %w", err)
	}
	pending, _, err := createBlockWriteFile(dir, blockReceiptPending, records.device)
	if err != nil {
		return out, err
	}
	defer func() { err = errors.Join(err, pending.Close()) }()
	out.RecordsControlSeen = true
	out.Work.Before, err = work.counts()
	if err != nil {
		return out, err
	}
	out.Records.Before, err = records.counts()
	if err != nil {
		return out, err
	}
	if out.Records.Before.AvailableBlocks < blockRecordsReserve+storageFrameLimit/blockWorkBytes || out.Records.Before.FreeInodes == 0 {
		return out, fmt.Errorf("insufficient records reserve for publishing a receipt")
	}
	runErr := runRestrictedBlockWorker(ctx, workFile, st, &out)
	var workErr error
	out.Work.AtFailure, workErr = work.counts()
	out.Records.AtFailure, err = records.counts()
	if err := errors.Join(runErr, workErr, err, blockContextError(ctx)); err != nil {
		return out, err
	}
	raw, err := makeBlockWriteReceipt(blockWriteBatch, boot, blockWriteInputSHA, blockWriteWorkerSHA, out, st.Dev, st.Ino)
	if err != nil {
		return out, err
	}
	if err := publishBlockWrite(dir, pending, raw, &out, renameBlockReceiptExclusive); err != nil {
		return out, err
	}
	after, err := records.counts()
	if err != nil {
		return out, err
	}
	out.RecordsAfter = &after
	if after.AvailableBlocks < blockRecordsReserve || after.FreeInodes != out.Records.AtFailure.FreeInodes {
		return out, fmt.Errorf("published receipt changed the records inode count or exhausted its reserve")
	}
	return out, nil
}

func operate(ctx context.Context, disk *os.File, boot string) (any, error) {
	if err := admitBlockWrite(disk); err != nil {
		return nil, err
	}
	for _, name := range []string{"crc16", "mbcache", "jbd2", "ext4"} {
		if err := loadModule(name); err != nil {
			return nil, err
		}
	}
	out, err := runBlockWrite(ctx, boot)
	if err == nil {
		err = flushFixtureCache(disk)
	}
	return out, err
}
