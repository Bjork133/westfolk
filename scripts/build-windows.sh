#!/usr/bin/env bash
# Кросс-сборка westfolk под Windows из Arch Linux.
#
# Требуется:
#   - rustup с таргетом x86_64-pc-windows-msvc;
#   - cargo-xwin (cargo install cargo-xwin --locked);
#   - clang-cl из пакета clang (нужен для сборки SQLite);
#   - ffmpeg.exe рядом с бинарём — только для скачивания mp4, на сборку не влияет.
set -euo pipefail

cd "$(dirname "$0")/.."

# Кросс-таргет живёт в rustup; системный rustc его не знает.
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v cargo-xwin >/dev/null 2>&1; then
    echo "нет cargo-xwin: cargo install cargo-xwin --locked" >&2
    exit 1
fi
if ! command -v clang-cl >/dev/null 2>&1; then
    echo "нет clang-cl: sudo pacman -S clang" >&2
    exit 1
fi

cargo xwin build --release -p westfolk-app --target x86_64-pc-windows-msvc

echo
echo "готово: target/x86_64-pc-windows-msvc/release/westfolk.exe"
echo "для скачивания mp4 положи ffmpeg.exe рядом с westfolk.exe"
