/* Non-root fixture. Only this test executable redirects the final spawn to itself. */
#include <spawn.h>
static int inspect_spawn(pid_t *, const char *, const posix_spawn_file_actions_t *,
                         const posix_spawnattr_t *, char *const [], char *const []);
#define posix_spawn inspect_spawn
#include "identity_run.c"
#undef posix_spawn

static int inspect_spawn(pid_t *pid, const char *path, const posix_spawn_file_actions_t *files,
                         const posix_spawnattr_t *attr, char *const args[], char *const env[]) {
    short flags;
    if (pid || strcmp(path, "/private/var/db/radishaxiom/ax-b01-g0/boot/g0-first-boot") ||
        strcmp(args[0], path) || strcmp(args[1], "--run") || args[2] ||
        strcmp(env[0], "PATH=/usr/bin:/bin") || strcmp(env[1], "LC_ALL=C") || env[2] ||
        posix_spawnattr_getflags(attr, &flags) || flags != (POSIX_SPAWN_SETEXEC | POSIX_SPAWN_CLOEXEC_DEFAULT))
        reject("unexpected production handoff");
    char self[PATH_MAX];
    uint32_t size = sizeof(self);
    if (_NSGetExecutablePath(self, &size)) reject("fixture path unavailable");
    char *const inspect[] = {self, "inspect", NULL};
    return posix_spawn(NULL, self, files, attr, inspect, env);
}

/* The fixture is linked with this entry point. Keep the included C main unchanged. */
int fixture_main(int argc, char **argv) {
    if (getuid() == 0 || geteuid() == 0 || argc < 2) reject("requires non-root fixture invocation");
    if (!strcmp(argv[1], "guard")) return main(argc - 1, argv + 1);
    if (!strcmp(argv[1], "digest") && argc == 3) {
        int fd = open(argv[2], O_RDONLY | O_NOFOLLOW);
        if (fd < 0) system_error("fixture input");
        verify_launcher(fd);
        close(fd);
    } else if (!strcmp(argv[1], "claim") && argc == 3) {
        int dir = open(argv[2], O_DIRECTORY | O_RDONLY | O_NOFOLLOW);
        if (dir < 0) system_error("fixture directory");
        claim_attempt(dir);
        close(dir);
    } else if (!strcmp(argv[1], "handoff")) {
        if (dup2(STDERR_FILENO, 40) != 40) system_error("fixture extra fd");
        enter_launcher();
    } else if (!strcmp(argv[1], "inspect")) {
        struct stat in, null, out, err;
        if (fstat(0, &in) || stat("/dev/null", &null) || !S_ISCHR(in.st_mode) || in.st_rdev != null.st_rdev ||
            (fcntl(0, F_GETFL) & O_ACCMODE) != O_RDONLY ||
            fstat(1, &out) || fstat(2, &err) || !S_ISFIFO(out.st_mode) || !S_ISFIFO(err.st_mode) ||
            fcntl(40, F_GETFD) != -1 || errno != EBADF || getenv("G0_TEST_INHERITED"))
            reject("unexpected file descriptors or environment after SETEXEC");
        printf("%d\n", getpid());
    } else {
        reject("unknown fixture case");
    }
    return 0;
}
