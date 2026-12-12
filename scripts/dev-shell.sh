#!/usr/bin/env bash
# Ouvre un shell interactif dans le conteneur de développement Podman.
# Prérequis sur l'hôte : uniquement Podman (rootless).
set -euo pipefail
source "$(dirname "$0")/_podman.sh"

run_in_container bash
