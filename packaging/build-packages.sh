#!/bin/sh
# Builds every package of a release from a release build: .deb, .rpm, Arch (.pkg.tar.zst) with
# nfpm, and a .tar.gz with an install script, plus SHA256SUMS. Needs nfpm.
#
#   cargo build --release && packaging/build-packages.sh 1.2.3
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version="${1:?usage: $0 VERSION}"
out="$root/dist"
cd "$root"

packaging/stage.sh "$out/root"

# No binary may need a glibc newer than the one the packages require (libc6 in nfpm.yaml): it
# would install and then fail to start on the older systems still supported.
glibc=$(sed -n 's/^ *- libc6 (>= \([0-9.]*\))$/\1/p' packaging/nfpm.yaml)
test -n "$glibc" || { echo "no libc6 dependency in packaging/nfpm.yaml" >&2; exit 1; }
too_new=$(find "$out/root" -type f | while IFS= read -r file; do
    need=$(objdump -T "$file" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' \
        | sort -uV | tail -n 1)
    if [ -n "$need" ] && [ "$(printf '%s\n%s\n' "$need" "$glibc" | sort -V | tail -n 1)" != "$glibc" ]; then
        echo "${file#"$out/root"} needs glibc $need, newer than $glibc"
    fi
done)
[ -z "$too_new" ] || { echo "$too_new" >&2; exit 1; }

mkdir -p "$out/packages" "$out/format"
rm -f "$out/packages/"*
for format in deb rpm archlinux; do
    # Installed as /usr/lib/simrig/package-format (nfpm.yaml): how the app updates itself.
    echo "$format" > "$out/format/$format"
    SIMRIG_VERSION="$version" nfpm package -f packaging/nfpm.yaml -p "$format" -t "$out/packages/"
done

tarball="simrig-$version-x86_64-linux"
rm -rf "$out/$tarball"
mkdir -p "$out/$tarball"
cp -a "$out/root" "$out/$tarball/root"
echo tarball > "$out/$tarball/root/usr/lib/simrig/package-format"
install -m 0755 packaging/tarball-install.sh "$out/$tarball/install.sh"
install -m 0755 packaging/postremove.sh "$out/$tarball/postremove.sh"
tar -C "$out" -czf "$out/packages/$tarball.tar.gz" "$tarball"
rm -rf "$out/$tarball"

(cd "$out/packages" && sha256sum -- * > SHA256SUMS)
ls -l "$out/packages"
