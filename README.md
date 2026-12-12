# BlocNote

Éditeur de texte **multi-plateforme** (Linux x86_64 / Windows x64), simple,
**persistant par défaut** et **100 % local** (aucun appel réseau).

- **Linux** : `blocnote-x86_64.AppImage` (autonome, aucune installation).
- **Windows** : `blocnote-windows-x64.zip` (**portable** : dézipper et lancer
  `blocnote.exe`) ; installateur NSIS optionnel (`packaging/windows/blocnote.nsi`).

## Fonctionnalités v1

- **Interface façon Notepad++** : barre de menus, barre d'outils à icônes, onglets
  (`●` modifié), barre d'état (Ln/Col, taille, encodage, EOL), thèmes clair/sombre, zoom.
- Onglets multiples, ouverture de fichiers (dialogue natif ou arguments CLI),
  couper/copier/coller via le presse-papiers système.
- **Types de fichiers reconnus par extension** (py, json, c, c++, java, xml,
  html, css, js, ts, rs, …) : filtres proposés dans « Enregistrer sous… », extension
  ajoutée automatiquement si absente, type affiché dans la barre d'état.
- **Coloration syntaxique** (syntect via egui_extras) selon le type du fichier,
  thème clair/sombre suivant l'UI ; désactivée au-delà de 2 Mo pour la perf.
- Recherche / remplacement (substring ou regex, dans l'onglet ou tous les onglets).
- Encodages (UTF-8 par défaut, BOM détecté, UTF-16 LE/BE) et fins de ligne
  (LF / CRLF / CR) affichées et modifiables depuis la barre d'état.
- **Session restaurée automatiquement** au démarrage (onglets, curseur, encodage).
- **Autosauvegarde** périodique (30 s) + **récupération après crash**.
- **Écriture atomique** des sauvegardes (jamais de fichier tronqué).
- Fichiers > 50 Mo ouverts en lecture seule.
- FR / EN.

## Développement

Prérequis sur l'hôte : **uniquement Podman** (rootless). Tout le reste (Rust,
appimagetool, xvfb…) vit dans le conteneur (`Containerfile`, Ubuntu 24.04).

```bash
scripts/dev-shell.sh                 # shell interactif dans le conteneur
scripts/test.sh                      # cargo test (+ couverture) dans le conteneur
scripts/lint.sh                      # rustfmt + clippy (-D warnings)
scripts/build-appimage.sh            # produit dist/blocnote-x86_64.AppImage (+ .sha256)
scripts/check-image-freshness.sh     # l'image de dev est-elle à jour ?
scripts/check-image-freshness.sh --update
```

Le dépôt est monté sur `/workspace` (`--userns=keep-id`) : on édite sur l'hôte,
on compile/teste/packague dans le conteneur.

## Utilisation

```bash
./blocnote-x86_64.AppImage                 # lance la GUI
./blocnote-x86_64.AppImage --version       # CLI
./blocnote-x86_64.AppImage notes.txt       # ouvre des fichiers au démarrage
# Windows : dézipper blocnote-windows-x64.zip puis lancer blocnote.exe
```

Raccourcis : Ctrl+N/O/S, Ctrl+F, Ctrl+Q.

## Stack

Rust (workspace `crates/core` + `crates/gui`) · egui/eframe (GUI) · noyau
testable sans GUI · `serde`/`dirs` (session, config) · encodages UTF-8/UTF-16
en `std` · `regex` (recherche) · `rfd` (dialogues fichiers) · appimagetool
(AppImage) · CI GitHub Actions (Linux + Windows, releases sur tags `v*`).

## Conception

- `CRITERES_CONCEPTION.md` — critères de conception (quoi).
- `docs/02-choix-de-conception.md` — justification de chaque choix (pourquoi).
- `docs/03-comparaison-avec-rust.md` — comparatif Qt 6/C++ vs Rust (décision actée : Rust).

## Licence

GPL-3.0 — voir `LICENSE`.
