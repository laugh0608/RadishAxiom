#!/bin/bash
# Deliver storage-01 exactly once. Supply this reviewed text to a clean system shell.
set -euo pipefail
set -C
umask 077
cd /

parent=/private/var/db/radishaxiom/ax-b01-g0
batch=$parent/storage-01
inputs=/Users/luobo/Code/RadishAxiom/.tmp/g0-storage-inputs-20261129-f
entry=/Users/luobo/Code/RadishAxiom/.tmp/g0-storage-entry-20261129-f

fail() { echo "$*" >&2; exit 2; }
metadata() {
    local actual listing
    actual=$(/usr/bin/stat -f '%HT|%u:%g:%OLp' "$1")
    [[ $actual == "$2" ]] || fail "unexpected metadata at $1: $actual"
    listing=$(/bin/ls -lde "$1")
    [[ $listing != *$'\n'* ]] || fail "unexpected ACL at $1"
}

# The unprivileged reader receives only a pipe. The bounded root-side sink owns the output FD.
reader='
use strict;
use warnings;
use Fcntl qw(O_RDONLY O_NOFOLLOW O_NONBLOCK S_ISREG);
my ($path, $length) = @ARGV;
$< == 501 && $> == 501 or die "unexpected source identity\n";
alarm 20;
sysopen(my $in, $path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or die "open $path: $!\n";
my @st = stat($in);
@st && S_ISREG($st[2]) && $st[3] == 1 && $st[4] == 501 && $st[7] == $length
    or die "source metadata changed at $path\n";
while ($length > 0) {
    my $n = sysread($in, my $buf, $length < 65536 ? $length : 65536);
    defined($n) && $n or die "short read at $path\n";
    print STDOUT $buf or die "source pipe: $!\n";
    $length -= $n;
}
my $extra = sysread($in, my $tail, 1);
defined($extra) && $extra == 0 or die "source length changed\n";
close STDOUT or die "close source pipe: $!\n";
'

deliver() {
    local src=$1 target=$batch/$2 mode=$3 bytes=$4 expected=$5 hash length
    /usr/bin/sudo -n -u '#501' -- /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C \
        /usr/bin/perl -e "$reader" -- "$src" "$bytes" | /usr/bin/head -c "$((bytes + 1))" > "$target"
    metadata "$target" 'Regular File|0:0:600'
    length=$(/usr/bin/stat -f '%l:%z' "$target")
    [[ $length == "1:$bytes" ]] || fail "link count or length mismatch at $target"
    hash=$(/usr/bin/shasum -a 256 "$target")
    [[ ${hash%% *} == "$expected" ]] || fail "SHA-256 mismatch at $target"
    case $mode in
        500|555) /usr/bin/codesign --verify --strict "$target" ;;
    esac
    /bin/chmod "$mode" "$target"
    metadata "$target" "Regular File|0:0:$mode"
    printf 'file=%s bytes=%s sha256=%s mode=%s\n' "$2" "$bytes" "$expected" "$mode"
}

[[ $# == 0 && $(/usr/bin/id -u) == 0 ]] || fail 'expected root delivery without arguments'
[[ $(/usr/bin/sw_vers -buildVersion) == 26A434 && $(/usr/bin/uname -m) == arm64 ]] || fail 'host changed'
account=$(/usr/bin/perl -e 'my @p=getpwnam("_raxcg0"); my @g=getgrnam("_raxcg0"); print join(" ", @p[2,3,8], $g[2])')
[[ $account == '850 850 /usr/bin/false 850' ]] || fail 'dedicated account or group changed'
membership=$(/usr/bin/dsmemberutil checkmembership -U _raxcg0 -G admin)
[[ $membership == 'user is not a member of the group' ]] || fail 'dedicated account admin status unconfirmed'
for path in / /private /private/var /private/var/db /private/var/db/radishaxiom "$parent"; do
    metadata "$path" 'Directory|0:0:755'
done

# A collision stops here. Keep the new batch private until every verification succeeds.
/bin/mkdir -m 0700 "$batch"
metadata "$batch" 'Directory|0:0:700'
/bin/mkdir -m 0755 "$batch/boot"
/bin/mkdir -m 0700 "$batch/entry"
/bin/mkdir -m 0711 "$batch/staging" "$batch/sealed" "$batch/records"
metadata "$batch/boot" 'Directory|0:0:755'
metadata "$batch/entry" 'Directory|0:0:700'
printf 'host=26A434 arm64\nidentity=_raxcg0 uid=850 gid=850 shell=/usr/bin/false admin=no\n'
deliver "$inputs/Image" boot/Image 444 36306944 a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17
deliver "$inputs/prepare.cpio.gz" boot/prepare.cpio.gz 444 3267482 d8704df0674fde4cc73e98c287a8cf842b18b57df7c038840e3b327c0ad9563e
deliver "$inputs/read.cpio.gz" boot/read.cpio.gz 444 2544004 8a3c07386dc5f336b6d48f2a105d12b1e4b183e18d7d3d838c098ac92ead33de
deliver "$inputs/storage-inspect" boot/storage-inspect 555 3644096 5f431adc791816680b3829bc73547a4d8f7b5de503acbabc2b842f8b53460b95
deliver "$entry/vm-prepare" boot/vm-prepare 555 78800 acb0d5eb0389e570ef088ef6eff8b66a13f98c476963790590ec6e244e8461c2
deliver "$entry/vm-read" boot/vm-read 555 78752 7731728f1e7676bdceae8d180406889ba2ec77667bca94d405d78e8935c42fa3
deliver "$entry/storage-once" entry/storage-once 500 2377072 f50684413dde8f914e96e1c8ee41d1aa777b0c8c80b36a1e2937511d9db244d9
for name in staging sealed records; do
    metadata "$batch/$name" 'Directory|0:0:711'
    contents=$(/bin/ls -A "$batch/$name")
    [[ -z $contents ]] || fail "unexpected contents in $name"
    printf 'empty=%s owner=0:0 mode=711\n' "$name"
done
/bin/chmod 0755 "$batch"
metadata "$batch" 'Directory|0:0:755'
printf 'batch=%s files=7 bytes=48297150 owner=0:0 acl=none signatures=4\ndelivery=verified\n' "$batch"
