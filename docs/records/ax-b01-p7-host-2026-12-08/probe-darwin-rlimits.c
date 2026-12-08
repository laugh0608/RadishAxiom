#define _DARWIN_C_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <sys/resource.h>

struct limit_case {
    const char *name;
    int resource;
    rlim_t target;
};

static int probe(const struct limit_case *test) {
    struct rlimit before;
    if (getrlimit(test->resource, &before) == -1) {
        perror("getrlimit before");
        return 1;
    }
    if (test->target > before.rlim_cur || test->target > before.rlim_max) {
        fprintf(stderr, "%s already has a lower limit\n", test->name);
        return 1;
    }

    // Each invocation changes only its own process limits and then exits.
    const struct rlimit requested = {test->target, test->target};
    const int result = setrlimit(test->resource, &requested);
    const int error = result == -1 ? errno : 0;
    struct rlimit after;
    if (getrlimit(test->resource, &after) == -1) {
        perror("getrlimit after");
        return 1;
    }
    printf("%s id=%d target=%ju result=%d errno=%d before=%ju/%ju after=%ju/%ju\n",
           test->name, test->resource, (uintmax_t)test->target, result, error,
           (uintmax_t)before.rlim_cur, (uintmax_t)before.rlim_max,
           (uintmax_t)after.rlim_cur, (uintmax_t)after.rlim_max);
    return 0;
}

int main(int argc, char **argv) {
    const rlim_t memory = 128ULL * 1024 * 1024;
    const struct limit_case cases[] = {
        {"RLIMIT_AS", RLIMIT_AS, memory},
        {"RLIMIT_RSS", RLIMIT_RSS, memory},
        {"RLIMIT_DATA", RLIMIT_DATA, memory},
        {"RLIMIT_NOFILE", RLIMIT_NOFILE, 64},
    };

    if (argc == 2) {
        for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
            if (strcmp(cases[i].name, argv[1]) == 0) {
                return probe(&cases[i]);
            }
        }
    }
    fputs("expected RLIMIT_AS, RLIMIT_RSS, RLIMIT_DATA, or RLIMIT_NOFILE\n", stderr);
    return 2;
}
