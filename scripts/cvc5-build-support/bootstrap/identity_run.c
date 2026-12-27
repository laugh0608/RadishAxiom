/* Fixed Darwin G0 first boot. Delivery pins this executable before granting root execute. */
#include <CommonCrypto/CommonDigest.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <pwd.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/acl.h>
#include <sys/stat.h>
#include <unistd.h>

#define ROOT "/private/var/db/radishaxiom/ax-b01-g0"
#define ENTRY ROOT "/run-entry/identity-run"
#define LAUNCHER ROOT "/boot/g0-first-boot"
static const char launcher_sha256[] = "ae3391bb1639f4675fa1102f19a5290b0043780ed50b59c29604b764858a65f3";
/* Use the same Darwin process-group ABI as the signed launcher. */
extern int process_groups(int capacity, gid_t *groups) __asm("_getgroups");

static _Noreturn void reject(const char *reason) {
    fprintf(stderr, "%s\n", reason);
    exit(2);
}

static _Noreturn void system_error(const char *operation) {
    perror(operation);
    exit(2);
}

static int protected_at(int parent, const char *name, mode_t mode) {
    int flags = S_ISDIR(mode) ? O_DIRECTORY : O_NONBLOCK;
    int fd = openat(parent, name, O_RDONLY | O_NOFOLLOW | O_CLOEXEC | flags);
    if (fd < 0) system_error(name);
    struct stat st;
    if (fstat(fd, &st)) system_error("protected metadata");
    if (st.st_mode != mode || st.st_uid != 0 || st.st_gid != 0 ||
        (S_ISREG(mode) && st.st_nlink != 1)) reject("protected object type, owner, mode or link count changed");
    acl_t acl = acl_get_fd_np(fd, ACL_TYPE_EXTENDED);
    if (!acl) {
        if (errno != ENOENT) system_error("read protected ACL");
    } else {
        acl_entry_t first;
        int rc = acl_get_entry(acl, ACL_FIRST_ENTRY, &first);
        int saved = errno;
        acl_free(acl);
        if (rc != -1 || saved != EINVAL) reject("unexpected protected ACL");
    }
    return fd;
}

static void verify_launcher(int fd) {
    enum { ExpectedBytes = 81728 };
    unsigned char data[ExpectedBytes + 1], digest[CC_SHA256_DIGEST_LENGTH];
    size_t used = 0;
    while (used < sizeof(data)) {
        ssize_t n = read(fd, data + used, sizeof(data) - used);
        if (n < 0) system_error("read signed launcher");
        if (!n) break;
        used += (size_t)n;
    }
    if (used != ExpectedBytes) reject("signed launcher length changed");
    CC_SHA256(data, (CC_LONG)used, digest);
    char hex[sizeof(digest) * 2 + 1];
    for (size_t i = 0; i < sizeof(digest); ++i) snprintf(hex + 2 * i, 3, "%02x", digest[i]);
    if (strcmp(hex, launcher_sha256)) reject("signed launcher SHA-256 changed");
}

static void claim_attempt(int dir) {
    int fd = openat(dir, "attempt", O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0400);
    if (fd < 0) system_error("reserve one-time entry");
    if (fsync(fd) || close(fd) || fsync(dir)) system_error("persist one-time reservation");
}

static void require_spawn(int error, const char *operation) {
    if (error) {
        errno = error;
        system_error(operation);
    }
}

static void enter_launcher(void) {
    posix_spawnattr_t attr;
    posix_spawn_file_actions_t files;
    require_spawn(posix_spawnattr_init(&attr), "spawn attributes");
    require_spawn(posix_spawnattr_setflags(&attr, POSIX_SPAWN_SETEXEC | POSIX_SPAWN_CLOEXEC_DEFAULT),
                  "spawn flags");
    require_spawn(posix_spawn_file_actions_init(&files), "spawn file actions");
    require_spawn(posix_spawn_file_actions_addopen(&files, STDIN_FILENO, "/dev/null", O_RDONLY, 0),
                  "replace stdin");
    for (int fd = STDOUT_FILENO; fd <= STDERR_FILENO; ++fd) {
        struct stat st;
        int flags = fcntl(fd, F_GETFL);
        if (flags < 0 || fstat(fd, &st) || !S_ISFIFO(st.st_mode) || (flags & O_ACCMODE) != O_WRONLY)
            reject("receipt output requires write-only pipes");
        require_spawn(posix_spawn_file_actions_addinherit_np(&files, fd), "inherit receipt pipe");
    }
    char *const args[] = {LAUNCHER, "--run", NULL};
    char *const env[] = {"PATH=/usr/bin:/bin", "LC_ALL=C", NULL};
    require_spawn(posix_spawn(NULL, LAUNCHER, &files, &attr, args, env), "exec signed launcher");
    reject("SETEXEC unexpectedly returned");
}

int main(int argc, char **argv) {
    (void)argv;
    if (argc != 1) reject("one-time entry accepts no arguments");
    if (getuid() != 0 || geteuid() != 0) reject("requires real and effective root");
    char executable[PATH_MAX];
    uint32_t length = sizeof(executable);
    if (_NSGetExecutablePath(executable, &length) || strcmp(executable, ENTRY))
        reject("expected installed absolute entry path");
    const gid_t primary = 850;
    struct passwd *user = getpwnam("_raxcg0");
    if (!user || user->pw_uid != 850 || user->pw_gid != primary || strcmp(user->pw_shell, "/usr/bin/false"))
        reject("dedicated account mismatch");
    struct group *group = getgrnam("_raxcg0");
    if (!group || group->gr_gid != primary) reject("dedicated primary group mismatch");

    int dir = protected_at(AT_FDCWD, "/", S_IFDIR | 0755);
    const char *components[] = {"private", "var", "db", "radishaxiom", "ax-b01-g0"};
    for (size_t i = 0; i < sizeof(components) / sizeof(*components); ++i) {
        int next = protected_at(dir, components[i], S_IFDIR | 0755);
        close(dir);
        dir = next;
    }
    int boot = protected_at(dir, "boot", S_IFDIR | 0755);
    int launcher = protected_at(boot, "g0-first-boot", S_IFREG | 0555);
    verify_launcher(launcher);
    close(launcher);
    close(boot);
    int entry = protected_at(dir, "run-entry", S_IFDIR | 0700);
    close(dir);
    close(protected_at(entry, "identity-run", S_IFREG | 0500));
    umask(0077);
    claim_attempt(entry);
    close(entry);

    if (chdir("/") || setgid(primary) || setgroups(1, &primary) || setuid(850))
        system_error("enter dedicated identity");
    gid_t groups[2];
    int count = process_groups(2, groups);
    if (count < 0) system_error("read process groups");
    if (getuid() != 850 || geteuid() != 850 || getgid() != primary || getegid() != primary ||
        count > 1 || (count == 1 && groups[0] != primary)) reject("dedicated credentials mismatch");
    enter_launcher();
}
