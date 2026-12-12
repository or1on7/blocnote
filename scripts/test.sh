#!/usr/bin/env bash
# Lance les tests (cargo test + résumé de couverture) dans le conteneur Podman.
set -euo pipefail
source "$(dirname "$0")/_podman.sh"

run_in_container_ci bash -c '
    set -e
    cargo test --workspace
    cargo llvm-cov --workspace --summary-only || true
'
