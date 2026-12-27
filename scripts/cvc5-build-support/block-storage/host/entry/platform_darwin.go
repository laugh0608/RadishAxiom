//go:build darwin && arm64

package main

/*
#include <errno.h>
#include <grp.h>
#include <membership.h>
#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/acl.h>
#include "storage_root.h"

static int check_acl(int fd) {
    acl_t acl = acl_get_fd_np(fd, ACL_TYPE_EXTENDED);
    if (!acl) return errno == ENOENT ? 0 : errno;
    acl_entry_t first;
    int rc = acl_get_entry(acl, ACL_FIRST_ENTRY, &first);
    int saved = errno;
    acl_free(acl);
    return rc == -1 && saved == EINVAL ? 0 : EACCES;
}

static int dedicated_account(void) {
    struct passwd *p = getpwnam("_raxcg0");
    if (!p || p->pw_uid != 850 || p->pw_gid != 850 || strcmp(p->pw_shell, "/usr/bin/false")) return 0;
    struct group *g = getgrnam("_raxcg0");
    if (!g || g->gr_gid != 850) return 0;
    struct group *admin = getgrnam("admin");
    uuid_t userID, groupID;
    int member = -1;
    return admin && !mbr_uid_to_uuid(850, userID) && !mbr_gid_to_uuid(admin->gr_gid, groupID)
        && !mbr_check_membership(userID, groupID, &member) && member == 0;
}
*/
import "C"
import (
	"fmt"
	"os"
	"syscall"
	"unsafe"
)

const base = C.STORAGE_ROOT

func checkACL(f *os.File) error {
	if code := C.check_acl(C.int(f.Fd())); code != 0 {
		return fmt.Errorf("%s ACL: %w", f.Name(), syscall.Errno(code))
	}
	return nil
}

func dedicatedAccount() bool { return C.dedicated_account() == 1 }

func publish(from, to string) error {
	old, newName := C.CString(from), C.CString(to)
	defer C.free(unsafe.Pointer(old))
	defer C.free(unsafe.Pointer(newName))
	if rc, err := C.renamex_np(old, newName, C.RENAME_EXCL); rc != 0 {
		return fmt.Errorf("publish %s: %w", to, err)
	}
	return syncDirectory(to)
}
