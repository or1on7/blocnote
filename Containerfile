# Image de développement / build pour BlocNote (Podman, rootless).
# Build :  podman build --layers -t localhost/blocnote-dev:latest -f Containerfile .
# Usage :  scripts/dev-shell.sh   (voir CRITERES_CONCEPTION.md §9)
FROM docker.io/library/ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive \
    APPIMAGE_EXTRACT_AND_RUN=1

# Outils + dépendances natives de compilation (eframe/glow/winit) + runtime X.
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl wget git file patchelf binutils \
        build-essential pkg-config \
        libgl1-mesa-dev libglu1-mesa-dev \
        libxkbcommon-dev libxkbcommon-x11-0 libxcb-cursor0 libxcb1-dev \
        libx11-dev libxrandr-dev libxi-dev libxcursor-dev libwayland-dev \
        libasound2-dev \
        xvfb xauth \
        python3 python3-pil \
    && rm -rf /var/lib/apt/lists/*

# Toolchain Rust stable.
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal \
    && rustup component add rustfmt clippy llvm-tools-preview \
    # Le registre est monté en volume nommé par les scripts (cache partagé) :
    # il doit être inscriptible quel que soit l'uid du conteneur (--userns=keep-id).
    && mkdir -p /usr/local/cargo/registry \
    && chmod 777 /usr/local/cargo/registry

# appimagetool (lancé avec APPIMAGE_EXTRACT_AND_RUN=1 : pas besoin de FUSE dans le conteneur).
ARG APPIMAGETOOL_RELEASE=continuous
RUN wget -q "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_RELEASE}/appimagetool-x86_64.AppImage" \
        -O /usr/local/bin/appimagetool \
    && chmod +x /usr/local/bin/appimagetool

# Couverture de tests (cargo llvm-cov).
RUN cargo install cargo-llvm-cov --locked

WORKDIR /workspace
VOLUME ["/workspace"]
CMD ["bash"]
