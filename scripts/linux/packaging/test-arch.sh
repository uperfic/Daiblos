#!/usr/bin/env bash
# Smoke-test a locally built, trusted Arch package without installing it.
set -euo pipefail

package="${1:?usage: test-arch.sh PACKAGE.pkg.tar.zst}"
root="$(mktemp -d)"
trap 'rm -rf -- "$root"' EXIT
app_id=io.github.uperfic.Daiblos.Manager
uuid=daiblos@uperfic.github.io

fail() { echo "FAIL: $*" >&2; exit 1; }

bsdtar -xf "$package" -C "$root"
grep -Fxq 'pkgname = daiblos-git' "$root/.PKGINFO" || fail 'package name'
grep -Fxq 'arch = x86_64' "$root/.PKGINFO" || fail 'package architecture'
for dependency in mpv gtk-layer-shell vulkan-driver webkit2gtk-4.1 libpulse ttf-dejavu bubblewrap xdg-dbus-proxy; do
    grep -Fxq "depend = $dependency" "$root/.PKGINFO" || fail "missing dependency: $dependency"
done

for program in daiblos daiblos-tools; do
    link="$root/usr/bin/$program"
    [[ -L "$link" && "$(readlink "$link")" == "../lib/daiblos/$program" ]] || fail "symlink: $program"
    [[ -x "$link" ]] || fail "not executable: $program"
    linked="$(ldd "$link")"
    ! grep -q 'not found' <<<"$linked" || fail "missing libraries for $program: $linked"
    "$link" --help >/dev/null || fail "$program --help"
done

for desktop in "$root/usr/share/applications/$app_id.desktop" \
    "$root/usr/share/applications/io.github.uperfic.Daiblos.Wallpaper.desktop"; do
    desktop-file-validate "$desktop" || fail "invalid desktop entry: $desktop"
done
appstreamcli validate --no-net "$root/usr/share/metainfo/$app_id.metainfo.xml"
[[ -s "$root/usr/share/icons/hicolor/256x256/apps/$app_id.png" ]] || fail 'missing app icon'
[[ -s "$root/usr/share/gnome-shell/extensions/$uuid/extension.js" ]] || fail 'missing GNOME extension'
[[ -s "$root/usr/share/gnome-shell/extensions/$uuid/metadata.json" ]] || fail 'missing extension metadata'
[[ -s "$root/usr/share/licenses/daiblos-git/LICENSE" ]] || fail 'missing license'
[[ -s "$root/usr/share/doc/daiblos/THIRD_PARTY_NOTICES.txt.gz" ]] || fail 'missing notices'
echo 'ok: package contents, linked libraries and CLI entry points'
