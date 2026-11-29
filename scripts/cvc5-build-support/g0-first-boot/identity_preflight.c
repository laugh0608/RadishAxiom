/* One-time Darwin G0 path review. Invoke only from the reviewed root-owned copy. */
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <pwd.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define REVIEW "/private/var/db/radishaxiom/ax-b01-g0/identity-review/group_access_review.py"
#define PYTHON "/Applications/Xcode.app/Contents/Developer/Library/Frameworks/Python3.framework/Versions/3.9/bin/python3.9"

static void require_spawn(int error, const char *operation) {
    if (error) {
        errno = error;
        perror(operation);
        exit(2);
    }
}

int main(int argc, char **argv) {
    (void)argv;
    const gid_t primary = 850;
    if (argc != 1 || getuid() != 0 || geteuid() != 0) {
        fputs("requires real and effective root and no arguments\n", stderr);
        return 2;
    }
    struct passwd *user = getpwnam("_raxcg0");
    if (!user || user->pw_uid != 850 || user->pw_gid != primary ||
        strcmp(user->pw_shell, "/usr/bin/false") != 0) {
        fputs("dedicated account mismatch\n", stderr);
        return 2;
    }
    struct group *group = getgrnam("_raxcg0");
    if (!group || group->gr_gid != primary) {
        fputs("dedicated primary group mismatch\n", stderr);
        return 2;
    }
    if (chdir("/") || setgid(primary) || setgroups(1, &primary) || setuid(850)) {
        perror("enter dedicated identity");
        return 2;
    }
    if (getuid() != 850 || geteuid() != 850 || getgid() != primary || getegid() != primary) {
        fputs("dedicated process ID mismatch\n", stderr);
        return 2;
    }

    /* Replace this process. Only write-only receipt pipes may cross the exec. */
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
        if (flags < 0 || fstat(fd, &st) || !S_ISFIFO(st.st_mode) || (flags & O_ACCMODE) != O_WRONLY) {
            fputs("receipt output requires write-only pipes\n", stderr);
            return 2;
        }
        require_spawn(posix_spawn_file_actions_addinherit_np(&files, fd), "inherit receipt pipe");
    }
    char *const args[] = {PYTHON, "-I", "-S", "-B", REVIEW, "--preflight", NULL};
    char *const env[] = {"PATH=/usr/bin:/bin", "LC_ALL=C", NULL};
    require_spawn(posix_spawn(NULL, PYTHON, &files, &attr, args, env), "exec dedicated observer");
    return 2; /* A successful SETEXEC never returns. */
}
