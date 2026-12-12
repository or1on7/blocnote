#!/usr/bin/env bash
# Fonctions communes aux scripts Podman de BlocNote.
set -euo pipefail

IMAGE="localhost/blocnote-dev:latest"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONTAINERFILE_HASH="$(sha256sum "$REPO_ROOT/Containerfile" | cut -d' ' -f1)"

# Construit l'image si elle n'existe pas encore (avec un label de fraîcheur).
ensure_image() {
    if ! podman image exists "$IMAGE"; then
        echo ">> Construction de l'image $IMAGE (premier lancement, peut prendre plusieurs minutes)"
        podman build --layers \
            --label "org.blocnote.containerfile=$CONTAINERFILE_HASH" \
            -t "$IMAGE" -f "$REPO_ROOT/Containerfile" "$REPO_ROOT"
    fi
}

# Supprime les conteneurs orphelins de notre image.
cleanup_stale() {
    local stale
    stale="$(podman ps -aq --filter "ancestor=$IMAGE" 2>/dev/null || true)"
    if [ -n "$stale" ]; then
        echo ">> Nettoyage de conteneurs orphelins : $stale"
        podman rm -f $stale >/dev/null 2>&1 || true
    fi
}

# Exécute une commande dans le conteneur de dev, dépôt monté sur /workspace.
# Le cache cargo (CARGO_HOME) vit dans /workspace/.cargo-home : le dépôt appartient
# à l'utilisateur hôte (--userns=keep-id), donc toujours inscriptible — contrairement
# à un volume nommé root-owned qui posait des "Permission denied".
run_in_container() {
    ensure_image
    podman run --rm -it --userns=keep-id \
        -v "$REPO_ROOT":/workspace:Z \
        -w /workspace \
        -e TERM="${TERM:-xterm}" \
        -e CARGO_HOME=/workspace/.cargo-home \
        "$IMAGE" "$@"
}

# Variante non interactive (CI / scripts automatisés).
run_in_container_ci() {
    ensure_image
    cleanup_stale
    podman run --rm --userns=keep-id \
        -v "$REPO_ROOT":/workspace:Z \
        -w /workspace \
        -e CARGO_HOME=/workspace/.cargo-home \
        "$IMAGE" "$@"
}
