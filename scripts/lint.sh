#!/usr/bin/env bash
# Lint + formatage dans le conteneur Podman : rustfmt et clippy (warnings = erreurs).
set -euo pipefail
source "$(dirname "$0")/_podman.sh"

run_in_container_ci bash -c '
    set -e
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
'
