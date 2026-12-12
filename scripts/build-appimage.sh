#!/usr/bin/env bash
# Construit l'AppImage Linux dans dist/ via le conteneur Podman.
# Prérequis sur l'hôte : Podman (rootless). Rien d'autre.
set -euo pipefail
source "$(dirname "$0")/_podman.sh"

mkdir -p "$REPO_ROOT/dist"

run_in_container_ci bash -c '
    set -e
    cargo build --release
    bash packaging/linux/build_appdir.sh
    appimagetool AppDir dist/blocnote-x86_64.AppImage
    sha256sum dist/blocnote-x86_64.AppImage > dist/blocnote-x86_64.AppImage.sha256
    echo ">> AppImage généré : dist/blocnote-x86_64.AppImage"
'
