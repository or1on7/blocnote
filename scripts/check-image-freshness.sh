#!/usr/bin/env bash
# Vérifie si l'image de dev Podman est à jour par rapport au Containerfile.
# Usage : scripts/check-image-freshness.sh [--update]
set -euo pipefail
source "$(dirname "$0")/_podman.sh"

if podman image exists "$IMAGE"; then
    LABEL="$(podman image inspect "$IMAGE" --format '{{ index .Config.Labels "org.blocnote.containerfile" }}' 2>/dev/null || true)"
    if [ "$LABEL" = "$CONTAINERFILE_HASH" ]; then
        echo ">> Image $IMAGE à jour"
        exit 0
    fi
fi

echo ">> Image $IMAGE obsolète ou absente"
if [ "${1:-}" = "--update" ]; then
    podman build --layers \
        --label "org.blocnote.containerfile=$CONTAINERFILE_HASH" \
        -t "$IMAGE" -f "$REPO_ROOT/Containerfile" "$REPO_ROOT"
    echo ">> Image reconstruite"
fi
