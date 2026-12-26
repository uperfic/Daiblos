# shellcheck shell=bash
# Shared by build-deb.sh and build-appimage.sh: build the two programs and lay them out under a
# `usr/` tree. Source it; do not run it.
#
# Environment:
#   CARGO_TARGET_DIR   cargo target directory (default: <repo>/target)
#   DAIBLOS_UI_BIN       prebuilt manager binary; skips building daiblos-ui (testing only)
#   DAIBLOS_TOOLS_BIN    prebuilt worker binary; skips building daiblos-tools
#   SOURCE_DATE_EPOCH  timestamp recorded in the package (default: now)

PACKAGING_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$PACKAGING_DIR/../../.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/target}"
EXT_UUID="daiblos@uperfic.github.io"
APP_ID="io.github.uperfic.Daiblos.Manager"
PROFILE=release
umask 022

die() { echo "packaging: $*" >&2; exit 1; }

workspace_version() {
    sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\([^"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml"
}

# Sets UI_BIN and TOOLS_BIN, building whatever was not supplied.
build_binaries() {
    local packages=() out="$TARGET_DIR/$PROFILE" flags=()
    [[ "$PROFILE" == release ]] && flags=(--release)
    [[ "$PROFILE" == dev ]] && out="$TARGET_DIR/debug"
    [[ "$PROFILE" != release && "$PROFILE" != dev ]] && flags=(--profile "$PROFILE")
    [[ -n "${DAIBLOS_TOOLS_BIN:-}" ]] || packages+=(-p daiblos-tools)
    [[ -n "${DAIBLOS_UI_BIN:-}" ]] || packages+=(-p daiblos-ui)
    if ((${#packages[@]})); then
        # Panic messages name source files: keep the builder's home and checkout folders out.
        local cargo_home="${CARGO_HOME:-$HOME/.cargo}" rust="${RUSTFLAGS:-}" c="" map
        for map in "$cargo_home=/cargo" "$REPO_DIR=/daiblos" "$TARGET_DIR=/target"; do
            rust+=" --remap-path-prefix=$map"
            c+=" -ffile-prefix-map=$map"
        done
        (cd "$REPO_DIR" && RUSTFLAGS="$rust" CFLAGS="${CFLAGS:-}$c" CXXFLAGS="${CXXFLAGS:-}$c" \
            cargo build --locked "${flags[@]}" "${packages[@]}")
    fi
    TOOLS_BIN="${DAIBLOS_TOOLS_BIN:-$out/daiblos-tools}"
    UI_BIN="${DAIBLOS_UI_BIN:-$out/daiblos-ui}"
    [[ -f "$TOOLS_BIN" ]] || die "worker binary not found: $TOOLS_BIN"
    [[ -f "$UI_BIN" ]] || die "manager binary not found: $UI_BIN"
}

# Writes hicolor icons under $1/share/icons from the 256x256 logo. Smaller sizes need
# ImageMagick or ffmpeg; without either, only the 256x256 icon is installed.
install_icons() {
    local logo="$REPO_DIR/crates/ui/assets/logo.png" size dir
    dir="$1/share/icons/hicolor/256x256/apps"
    install -Dm644 "$logo" "$dir/$APP_ID.png"
    for size in 32 48 64 128; do
        dir="$1/share/icons/hicolor/${size}x${size}/apps"
        mkdir -p "$dir"
        if command -v magick >/dev/null; then
            magick "$logo" -resize "${size}x${size}" "$dir/$APP_ID.png"
        elif command -v convert >/dev/null; then
            convert "$logo" -resize "${size}x${size}" "$dir/$APP_ID.png"
        elif command -v ffmpeg >/dev/null; then
            ffmpeg -loglevel error -y -i "$logo" -vf "scale=$size:$size:flags=lanczos" \
                -frames:v 1 "$dir/$APP_ID.png"
        else
            echo "packaging: no image resizer found; skipping the ${size}px icon" >&2
            rmdir -p --ignore-fail-on-non-empty "$dir"
            continue
        fi
        chmod 644 "$dir/$APP_ID.png"
    done
}

# Lays out the program files under $1 (a `usr` directory). Both programs live in the same
# directory so the manager finds its worker next to its own (symlink-resolved) executable.
install_tree() {
    local usr="$1" version date lib ext
    version="$(workspace_version)"
    date="$(date -u -d "@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y-%m-%d)"
    lib="$usr/lib/daiblos"
    ext="$usr/share/gnome-shell/extensions/$EXT_UUID"

    install -Dm755 "$UI_BIN" "$lib/daiblos"
    install -Dm755 "$TOOLS_BIN" "$lib/daiblos-tools"
    if command -v strip >/dev/null; then
        local bin
        for bin in "$lib/daiblos" "$lib/daiblos-tools"; do
            [[ "$(head -c4 "$bin" | tail -c3)" == ELF ]] && strip --strip-unneeded "$bin"
        done
    fi
    if grep -aqF "$HOME/" "$lib/daiblos" "$lib/daiblos-tools"; then
        echo "packaging: the programs contain paths below $HOME" >&2
    fi
    mkdir -p "$usr/bin"
    ln -s ../lib/daiblos/daiblos "$usr/bin/daiblos"
    ln -s ../lib/daiblos/daiblos-tools "$usr/bin/daiblos-tools"

    local file
    local plugin="io.github.uperfic.Daiblos.wallpaper"
    for file in metadata.json contents/ui/{main,Display}.qml contents/ui/bridge/{Desktop.qml,qmldir}; do
        install -Dm644 "$REPO_DIR/linux/plasma/$plugin/$file" "$usr/share/plasma/wallpapers/$plugin/$file"
    done
    for file in "$REPO_DIR/linux/gnome-shell-extension/$EXT_UUID"/*; do
        install -Dm644 "$file" "$ext/$(basename "$file")"
    done
    install -Dm644 "$PACKAGING_DIR/$APP_ID.desktop" "$usr/share/applications/$APP_ID.desktop"
    install -Dm644 "$REPO_DIR/linux/io.github.uperfic.Daiblos.Wallpaper.desktop" \
        "$usr/share/applications/io.github.uperfic.Daiblos.Wallpaper.desktop"
    mkdir -p "$usr/share/metainfo"
    sed -e "s/@VERSION@/$version/" -e "s/@DATE@/$date/" \
        "$PACKAGING_DIR/$APP_ID.metainfo.xml" >"$usr/share/metainfo/$APP_ID.metainfo.xml"
    install_icons "$usr"

    local doc="$usr/share/doc/daiblos"
    mkdir -p "$doc"
    cat >"$doc/copyright" <<COPYRIGHT
Upstream-Name: daiblos
Source: https://github.com/uperfic/Daiblos
Copyright: 2026 daiblos contributors
License: GPL-3.0-only

daiblos is free software: you can redistribute it and/or modify it under the terms of
version 3 of the GNU General Public License as published by the Free Software Foundation. It
comes without any warranty. The full license text is distributed with this package or
in the distribution's common license directory.

THIRD_PARTY_NOTICES.txt.gz holds the notices of earlier releases (MIT OR Apache-2.0) and
describes third-party components; on Linux libmpv is not bundled, it comes from the
distribution's own package.
COPYRIGHT
    gzip -9n <"$REPO_DIR/THIRD_PARTY_NOTICES.txt" >"$doc/THIRD_PARTY_NOTICES.txt.gz"
    find "$usr" -type d -exec chmod 755 {} +
    find "$doc" "$usr/share/metainfo" -type f -exec chmod 644 {} +
}
