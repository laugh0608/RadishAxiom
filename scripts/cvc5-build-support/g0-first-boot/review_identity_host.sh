#!/bin/sh
# One authorized macOS host batch. Arguments carry the three pinned file bodies as base64.
set -eu
umask 077
cd /
root=/private/var/db/radishaxiom/ax-b01-g0
review="$root/identity-review"
python=/Applications/Xcode.app/Contents/Developer/Library/Frameworks/Python3.framework/Versions/3.9/bin/python3.9

fail() { echo "$*" >&2; exit 2; }

metadata() {
    actual=$(/usr/bin/stat -f '%HT|%u:%g:%OLp' "$1")
    [ "$actual" = "$2" ] || fail "metadata mismatch: $1 ($actual)"
    listing=$(/bin/ls -lde "$1")
    printf '%s\n' "$listing" | /usr/bin/awk 'END {exit (NR != 1)}' || fail "unexpected ACL: $1"
}

pinned() {
    line=$(/usr/bin/shasum -a 256 "$1")
    [ "${line%% *}" = "$2" ] || fail "SHA-256 mismatch: $1"
}

deliver() {
    printf '%s' "$1" | /usr/bin/base64 -D > "$review/$2"
    pinned "$review/$2" "$3"
    /bin/chmod "$4" "$review/$2"
    metadata "$review/$2" "Regular File|0:0:$4"
    [ "$(/usr/bin/stat -f %l "$review/$2")" = 1 ] || fail "unexpected link: $2"
}

cleanup() {
    result=$1
    trap - EXIT HUP INT TERM
    set +e
    # mkdir below succeeds exclusively in a verified root-owned parent.
    /bin/rm -f "$review/identity-preflight" "$review/credential_review.py" "$review/group_access_review.py" \
        "$review/group-850" "$review/group-12" "$review/group-61" "$review/group-701" "$review/group-100"
    rm_status=$?
    /bin/rmdir "$review"
    dir_status=$?
    printf 'cleanup_files_exit=%s\ncleanup_directory_exit=%s\n' "$rm_status" "$dir_status"
    [ "$rm_status" = 0 ] && [ "$dir_status" = 0 ] || exit 3
    exit "$result"
}

[ "$#" = 3 ] && [ "$(/usr/bin/id -u)" = 0 ] || fail "expected root and three pinned file bodies"
[ "${#1}:${#2}:${#3}" = "46444:7072:4496" ] || fail "unexpected transfer lengths"
[ "$(/usr/bin/sw_vers -buildVersion)" = 26A434 ] || fail "host build changed"
for dir in / /private /private/var /private/var/db /private/var/db/radishaxiom "$root" "$root/boot"; do
    metadata "$dir" 'Directory|0:0:755'
done
metadata "$root/records" 'Directory|850:850:700'
metadata "$root/boot/g0-first-boot" 'Regular File|0:0:555'
metadata "$root/boot/Image" 'Regular File|0:0:444'
metadata "$root/boot/initramfs.cpio.gz" 'Regular File|0:0:444'
pinned "$root/boot/g0-first-boot" ae3391bb1639f4675fa1102f19a5290b0043780ed50b59c29604b764858a65f3
pinned "$root/boot/Image" a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17
pinned "$root/boot/initramfs.cpio.gz" a6fb5c3b93fe38dab1ab68e478501c723200e7ade9d8ef3af74947272b0a42cb
pinned "$python" c5a13e37785524fbc0384539d3c99aa4f888cb7c89e13e0bf0018436378b13bc
/usr/bin/codesign --verify --strict "$root/boot/g0-first-boot"
/usr/bin/codesign --verify --strict "$python"

/bin/mkdir -m 700 "$review"
trap 'cleanup $?' EXIT
trap 'exit 2' HUP INT TERM
metadata "$review" 'Directory|0:0:700'
deliver "$1" identity-preflight 251c0a3457e48b6d8785bc8c10c5213eeeb0050b913ca3a6c72fc5c9487757e7 500
deliver "$2" credential_review.py 7a717ef64c80664a2d55e59e6a788422699645e131872029dd78f08024b23b48 444
deliver "$3" group_access_review.py af1749d7e0f1336db9cb9cb35df8e233fc6950834486a4f4a62d94166b9417a5 444
/usr/bin/codesign --verify --strict "$review/identity-preflight"
for gid in 850 12 61 701 100; do
    file="$review/group-$gid"
    : > "$file"
    /usr/sbin/chown "0:$gid" "$file"
    /bin/chmod 0040 "$file"
    metadata "$file" "Regular File|0:$gid:40"
done
/bin/chmod 0755 "$review"
metadata "$review" 'Directory|0:0:755'
echo 'protected_delivery=verified'

if /usr/bin/sudo -n -u _raxcg0 -g _raxcg0 -- /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C \
        "$python" -I -S -B "$review/group_access_review.py" --baseline </dev/null; then
    echo 'baseline_exit=0'
else
    result=$?
    echo "baseline_exit=$result"
    exit "$result"
fi

# Command substitution supplies a write-only pipe and preserves the executable's exit status.
result=0
observed=$("$review/identity-preflight" </dev/null 2>&1) || result=$?
printf '%s\ncandidate_chain_exit=%s\n' "$observed" "$result"
exit "$result"
