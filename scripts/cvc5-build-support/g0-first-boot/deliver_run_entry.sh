#!/bin/sh
# Delivery only, in a clean environment. The sole argument contains the pinned binary as base64.
set -eu
umask 077
cd /
root=/private/var/db/radishaxiom/ax-b01-g0
dir="$root/run-entry"
entry="$dir/identity-run"
digest=dc4fa1a7742a2b8e59bb1169b104344f095d592dea8b955b633cc8c61625f4d9

fail() { echo "$*" >&2; exit 2; }

metadata() {
    actual=$(/usr/bin/stat -f '%HT|%u:%g:%OLp' "$1")
    [ "$actual" = "$2" ] || fail "metadata mismatch: $1 ($actual)"
    listing=$(/bin/ls -lde "$1")
    printf '%s\n' "$listing" | /usr/bin/awk 'END {exit (NR != 1)}' || fail "unexpected ACL: $1"
}

pinned_file() {
    [ "$(/usr/bin/stat -f '%l:%z' "$1")" = "1:$2" ] || fail "link count or length mismatch: $1"
    line=$(/usr/bin/shasum -a 256 "$1")
    [ "${line%% *}" = "$3" ] || fail "SHA-256 mismatch: $1"
}

finish() {
    result=$?
    trap - EXIT HUP INT TERM
    if [ "$result" != 0 ]; then
        # A directory collision fails before this trap is installed.
        [ ! -e "$dir/attempt" ] && [ ! -L "$dir/attempt" ] || fail "reservation present; retain delivery"
        /bin/rm -f "$dir/incoming" "$entry"
        /bin/rmdir "$dir"
    fi
    exit "$result"
}

[ "$#" = 1 ] && [ "$(/usr/bin/id -u)" = 0 ] || fail "expected root and the signed entry body"
[ "${#1}" = 47512 ] || fail "unexpected transfer length"
[ "$(/usr/bin/sw_vers -buildVersion)" = 26A434 ] || fail "host build changed"
for parent in / /private /private/var /private/var/db /private/var/db/radishaxiom "$root" "$root/boot"; do
    metadata "$parent" 'Directory|0:0:755'
done
metadata "$root/records" 'Directory|850:850:700'
metadata "$root/boot/g0-first-boot" 'Regular File|0:0:555'
metadata "$root/boot/Image" 'Regular File|0:0:444'
metadata "$root/boot/initramfs.cpio.gz" 'Regular File|0:0:444'
pinned_file "$root/boot/g0-first-boot" 81728 ae3391bb1639f4675fa1102f19a5290b0043780ed50b59c29604b764858a65f3
pinned_file "$root/boot/Image" 36306944 a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17
pinned_file "$root/boot/initramfs.cpio.gz" 1801852 a6fb5c3b93fe38dab1ab68e478501c723200e7ade9d8ef3af74947272b0a42cb
/usr/bin/codesign --verify --strict "$root/boot/g0-first-boot"

/bin/mkdir -m 0700 "$dir"
trap finish EXIT
trap 'exit 2' HUP INT TERM
metadata "$dir" 'Directory|0:0:700'
printf '%s' "$1" | /usr/bin/base64 -D > "$dir/incoming"
pinned_file "$dir/incoming" 35632 "$digest"
/usr/bin/codesign --verify --strict "$dir/incoming"
/bin/chmod 0500 "$dir/incoming"
/bin/mv "$dir/incoming" "$entry"
metadata "$entry" 'Regular File|0:0:500'
pinned_file "$entry" 35632 "$digest"
/usr/bin/codesign --verify --strict "$entry"
[ ! -e "$dir/attempt" ] && [ ! -L "$dir/attempt" ] || fail "unexpected existing reservation"
printf 'directory=%s root:wheel 0700\nentry=%s root:wheel 0500\nsha256=%s\nbytes=35632\n' "$dir" "$entry" "$digest"
printf 'links=1\nacl=none\nsignature=verified\nreservation=absent\ndelivery=verified\n'
