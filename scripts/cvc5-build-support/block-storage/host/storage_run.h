// Included only in the role-specific execution build.
#include <grp.h>
#include <mach-o/dyld.h>
#include <signal.h>
#include <sys/sysctl.h>
#include <time.h>

#include "entry/storage_root.h"
#if STORAGE_RO
#define STORAGE_DISK "sealed/work.raw"
#else
#define STORAGE_DISK "staging/work.raw"
#endif
#if STORAGE_BLOCK_WRITE
#define STORAGE_WORK_SECONDS 100
#define STORAGE_ALARM_SECONDS 125
#else
#define STORAGE_WORK_SECONDS 65
#define STORAGE_ALARM_SECONDS 90
#endif

extern int processGroups(int, gid_t *) __asm("_getgroups");

static void checkRunAuthority(void) {
    char path[PATH_MAX], build[32];
    uint32_t pathSize = sizeof(path);
    size_t size = sizeof(build);
    require(!_NSGetExecutablePath(path, &pathSize) && !strcmp(path, STORAGE_ROOT "/boot/vm-" STORAGE_ROLE),
            @"expected installed storage worker");
    require(!sysctlbyname("kern.osversion", build, &size, NULL, 0) && size == sizeof("26A434") &&
            !strcmp(build, "26A434"), @"unexpected host build");
    gid_t groups[2];
    int n = processGroups(2, groups);
    require(getuid() == 850 && geteuid() == 850 && getgid() == 850 && getegid() == 850 &&
            (n == 0 || (n == 1 && groups[0] == 850)), @"unexpected storage worker credentials");
    // Only root can open this single-link file. The parent passes its open read descriptor.
    struct stat fd, name;
    require(!fstat(0, &fd) && !lstat(STORAGE_ROOT "/records/" STORAGE_ROLE ".attempt", &name) &&
            fd.st_dev == name.st_dev && fd.st_ino == name.st_ino && fd.st_nlink == 1 &&
            fd.st_mode == (S_IFREG | 0400) && !fd.st_uid && !fd.st_gid &&
            (fcntl(0, F_GETFL) & O_ACCMODE) == O_RDONLY, @"missing role reservation");
}

@interface StorageStop : NSObject <VZVirtualMachineDelegate>
@property(nonatomic, weak) VZVirtualMachine *instance;
@property BOOL guestStopped;
@property BOOL failed;
@end

@implementation StorageStop
- (void)guestDidStopVirtualMachine:(VZVirtualMachine *)vm {
    if (vm == self.instance) self.guestStopped = YES;
    else self.failed = YES;
}
- (void)virtualMachine:(VZVirtualMachine *)vm didStopWithError:(NSError *)err {
    self.failed = YES;
    fprintf(stderr, "stop_callback_error=%ld same_instance=%d\n", (long)err.code, vm == self.instance);
}
@end

static volatile sig_atomic_t interrupted;
static void cancelStorage(int sig) { interrupted = sig; }
static void storageDeadline(int sig) { (void)sig; _exit(124); }

static int runStorageVM(NSPipe *pipe, VZVirtualMachine *(^makeInstance)(void)) {
    int fd = pipe.fileHandleForReading.fileDescriptor;
    int flags = fcntl(fd, F_GETFL);
    require(flags >= 0 && !fcntl(fd, F_SETFL, flags | O_NONBLOCK), @"cannot bound serial reads");
    signal(SIGTERM, cancelStorage);
    signal(SIGHUP, cancelStorage);
    signal(SIGINT, cancelStorage);
    signal(SIGALRM, storageDeadline);
    uint64_t start = clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW);
    alarm(STORAGE_ALARM_SECONDS);
    __block BOOL started = NO, startFailed = NO;
    VZVirtualMachine *vm = makeInstance();
    StorageStop *stop = [StorageStop new];
    stop.instance = vm;
    vm.delegate = stop;
    [vm startWithCompletionHandler:^(NSError *err) {
        started = !err;
        startFailed = err != nil;
        if (err) fprintf(stderr, "start_error=%ld\n", (long)err.code);
    }];
    BOOL stopped = NO, eof = NO, forced = NO;
    const char *failure = NULL;
    size_t length = 0;
    while (clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) - start < (STORAGE_ALARM_SECONDS - 1ULL) * NSEC_PER_SEC) {
        @autoreleasepool {
            if (!eof) {
                uint8_t data[4096];
                ssize_t n = read(fd, data, sizeof(data));
                if (n > 0) {
                    size_t keep = MIN((size_t)n, STORAGE_FRAME_BYTES - length);
                    if (keep && write(STDOUT_FILENO, data, keep) != (ssize_t)keep) failure = "frame-output";
                    length += keep;
                    if (keep != (size_t)n) failure = "frame-overflow";
                } else if (!n) eof = YES;
                else if (errno != EAGAIN && errno != EINTR) failure = "serial-read";
            }
            if (startFailed || stop.failed) failure = "virtualization";
            if (interrupted) failure = "cancelled";
            if (clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) - start >= STORAGE_WORK_SECONDS * (uint64_t)NSEC_PER_SEC)
                failure = failure ?: "work-deadline";
            if (vm && (stop.guestStopped || stop.failed || startFailed || forced) && vm.state == VZVirtualMachineStateStopped) {
                stopped = YES;
                vm = nil;
                [pipe.fileHandleForWriting closeFile];
            }
            if (stopped && eof) break;
            if (failure && vm.canStop && !forced) {
                forced = YES;
                [vm stopWithCompletionHandler:^(NSError *err) { if (err) stop.failed = YES; }];
            }
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.02, false);
        }
    }
    BOOL ok = !failure && started && stop.guestStopped && stopped && eof && !forced && length >= 2;
    fprintf(stderr, "role=%s start_ok=%d guest_stop=%d stopped=%d eof=%d forced=%d frame_bytes=%zu outcome=%s\n",
            STORAGE_ROLE, started, stop.guestStopped, stopped, eof, forced, length,
            ok ? "instance-exited" : (failure ?: "unconfirmed"));
    alarm(0);
    return ok ? 0 : 1;
}
