#!/usr/bin/env bash
# Package the release build of lumen-app for one platform into dist/ (used by .github/workflows/release.yml).
#   packaging/package.sh linux    -> Lumen3D-<v>-linux-x86_64.tar.gz and a .deb (needs cargo-deb)
#   packaging/package.sh macos    -> Lumen3D-<v>-macos-arm64.dmg (Lumen3D.app inside)
#   packaging/package.sh windows  -> Lumen3D-<v>-windows-x86_64.zip and -setup.exe (needs Inno Setup 6)
# The files are not code-signed yet (PRD-3 §8 decision): operating systems warn on first open.
set -euo pipefail
os=${1:?linux, macos or windows}
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/lumen-app/Cargo.toml | head -1)
name="Lumen3D-$ver"
mkdir -p dist
stage() { # stage <dir> <binary>: the app, its licences, README and the examples
  mkdir -p "$1"; cp "$2" README.md LICENSE-MIT LICENSE-APACHE "$1/"; cp -R examples "$1/"
}
case "$os" in
  linux)
    stage "dist/$name-linux-x86_64" target/release/lumen-app
    tar -C dist -czf "dist/$name-linux-x86_64.tar.gz" "$name-linux-x86_64"
    rm -rf "dist/$name-linux-x86_64"
    cargo deb -p lumen-app --no-build --no-strip --output "dist/$name-linux-x86_64.deb"
    ;;
  macos)
    app="dist/dmg/Lumen3D.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp target/release/lumen-app "$app/Contents/MacOS/"
    sed "s/__VERSION__/$ver/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
    cp -R examples README.md LICENSE-MIT LICENSE-APACHE "$app/Contents/Resources/"
    ln -s /Applications dist/dmg/Applications # drag-to-install
    hdiutil create -volname "Lumen3D $ver" -srcfolder dist/dmg -ov -format UDZO "dist/$name-macos-arm64.dmg"
    rm -rf dist/dmg
    ;;
  windows)
    stage "dist/$name-windows-x86_64" target/release/lumen-app.exe
    (cd dist && 7z a -tzip "$name-windows-x86_64.zip" "$name-windows-x86_64" > /dev/null)
    rm -rf "dist/$name-windows-x86_64"
    LUMEN_VERSION="$ver" "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" packaging/windows/lumen3d.iss
    ;;
  *) echo "unknown platform $os" >&2; exit 2 ;;
esac
ls -l dist
