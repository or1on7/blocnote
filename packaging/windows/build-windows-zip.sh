#!/usr/bin/env bash
# Construit le ZIP portable Windows dist/blocnote-windows-x64.zip.
# À exécuter SUR Windows (CI : runner windows-latest, Git Bash) :
#   cargo build --release --target x86_64-pc-windows-msvc  puis zip du .exe.
set -euo pipefail
cd "$(dirname "$0")/../.."

cargo build --release --target x86_64-pc-windows-msvc

mkdir -p dist/windows
cp target/x86_64-pc-windows-msvc/release/blocnote.exe dist/windows/

cd dist/windows
python -m zipfile -c ../blocnote-windows-x64.zip blocnote.exe
cd ..
sha256sum blocnote-windows-x64.zip > blocnote-windows-x64.zip.sha256
echo ">> ZIP portable généré : dist/blocnote-windows-x64.zip"
