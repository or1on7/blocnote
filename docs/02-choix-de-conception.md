# BlocNote — Choix de conception et justifications

Ce document explique **le pourquoi** de chaque grand choix acté dans
`CRITERES_CONCEPTION.md` (le « quoi »). Chaque choix mentionne les alternatives
écartées et les risques retenus.

**Décision actée (2026-12-12) : le projet est écrit en Rust.** Le stack Qt 6/C++
a d'abord été retenu puis écarté après comparaison (voir
`docs/03-comparaison-avec-rust.md`).

---

## 1. Stack : Rust + egui, build Cargo

**Choix** : langage **Rust**, GUI **egui** (100 % Rust, immediate mode), build avec
**Cargo** (workspace `crates/core` + `crates/gui`).

**Justification**
- **Sûreté mémoire** : pas de pointeurs nus, pas de data races ⇒ moins de bugs de
  corruption sur les buffers ouverts, ce qui colle directement au principe
  « zéro perte de données » (§3 ci-dessous).
- **Binaire autonome** : un seul exécutable (quasi statique) ⇒ AppImage **petit et
  fiable** (pas de Qt ni de plugins à embarquer) et **ZIP Windows trivial** (critère
  exigé : installation possible en ZIP portable).
- **Cross-compilation** : `cargo build --target x86_64-pc-windows-gnu` depuis Linux
  est réaliste ⇒ potentiellement une seule CI pour les deux OS.
- **Toolchain éprouvé dans ce workspace** : le projet `screenshot` produit déjà un
  AppImage en Rust (`appimagetool` / AppImageBuilder).
- **Écosystème** : `cargo test`, `clippy`, `rustfmt`, `cargo-fuzz`, couverture avec
  `cargo-llvm-cov` — chaîne qualité native.

**Alternatives écartées**
- *Qt 6 / C++* : GUI desktop mature et `QPlainTextEdit` prêt à l'emploi, mais AppImage
  alourdi (Qt + plugins platform), pas de cross-compilation simple vers Windows,
  chaîne d'outils C++ plus lourde (CMake, clang-tidy). Écarté — comparatif complet
  dans `docs/03-comparaison-avec-rust.md`.
- *Slint* : excellente alternative à egui (UI déclarative `.slint`, rendu plus
  « natif ») — gardée en option si egui se révèle trop limité pour les menus/onglets.
- *gtk4-rs* : natif Linux (utilisé par `screenshot`), mais moins naturel sur Windows
  et l'AppImage doit s'appuyer sur le GTK du système hôte.
- *Tauri / webview* : embarque un moteur web — trop lourd pour un éditeur natif simple.

**Risques retenus** : egui fournit des menus/boîtes de dialogue custom (pas natifs
OS) ; le composant d'édition doit être assemblé (§4). Mitigations : UI simple
volontairement, tests du noyau indépendants de l'UI.

## 2. Architecture : workspace Cargo, noyau `core` sans dépendance GUI

**Choix** : workspace avec deux crates — `crates/core` (bibliothèque `blocnote-core`)
et `crates/gui` (binaire egui).

**Justification**
- Les règles les plus sensibles — encodage, fins de ligne, session, autosave,
  récupération après crash — vivent dans `core` et sont **testables avec
  `cargo test` sans lancer d'interface** (rapide, reproductible en CI headless).
- La GUI egui ne dépend que de l'API publique de `core` ; on peut la remplacer
  (egui → Slint) sans toucher au noyau.
- Les I/O lourdes (recherche multi-fichiers, gros fichiers) tournent sur des threads
  dédiés (std + canaux `mpsc`), hors du thread UI.

**Risque retenu** : deux crates = un peu plus de structure ; justifié par la
testabilité.

## 3. Persistance par défaut (zéro perte de données)

**Choix** : session restaurée automatiquement, autosauvegarde périodique (30–60 s),
écriture atomique, détection de modification externe — tout activé par défaut.

**Justification**
- Principe directeur du projet : un éditeur qui perd du travail détruit la confiance.
- **Écriture atomique** : écrire dans un fichier temporaire (`tempfile`) puis
  renommer (`fs::rename`), en préservant les permissions — un crash pendant
  `Ctrl+S` ne laisse jamais un fichier tronqué. En Rust, `tempfile` rend cela
  idiomatique et sûr.
- **Session** dans le répertoire de config utilisateur via le crate `dirs`
  (`$XDG_CONFIG_HOME/blocnote/session.json`, `%APPDATA%\BlocNote\session.json`),
  sérialisée avec `serde_json`.
- **Autosave** dans un répertoire de secours séparé
  (`~/.local/share/blocnote/autosave/`, `%LOCALAPPDATA%\BlocNote\autosave\`) :
  jamais à la place du fichier de l'utilisateur ; la récupération après crash
  compare session + autosave et restaure le plus récent.

**Alternatives écartées**
- Autosauvegarde *à la place du fichier source* : écrase silencieusement la version
  antérieure — dangereux.
- Verrouillage de fichiers : fichiers orphelins bloquants ; remplacé par la détection
  de modification externe (mtime/taille relus périodiquement).

**Risques retenus** : l'autosave consomme un peu d'espace disque (nettoyé à la
fermeture normale) ; la restauration de session peut surprendre — désactivable
explicitement.

## 4. Composant d'édition : `egui::TextEdit` multiligne en v1

**Choix** : v1 sur le `TextEdit` multiligne d'egui (undo/redo multi-niveaux intégré,
police monospace via `.code_editor()`) ; en v1.1, `egui_code_editor` ou un composant
custom bâti sur `ropey` (structure de texte en corde, efficace pour les gros
fichiers) + `syntect` (coloration syntaxique).

**Justification**
- En v1 « simple », le `TextEdit` d'egui suffit : édition, undo/redo, curseur exposé
  (`response.cursor_range`) pour la barre d'état et la restauration de session.
- Les gros fichiers sont bornés par le seuil lecture seule (§11), donc pas besoin
  de `ropey` immédiatement.
- Le contenu vit dans `core::Document` (`String` en v1), indépendant du widget :
  on peut remplacer le composant d'édition sans toucher au noyau.

**Alternative écartée** : porter `QPlainTextEdit` (Qt) — hors stack retenu.

## 5. Encodages et fins de ligne comme métadonnées du document

**Choix** : UTF-8 sans BOM par défaut, détection du BOM, EOL détectée à l'ouverture,
les deux affichées et convertibles depuis la barre d'état. UTF-16 géré en `std`
(`str::encode_utf16` / `String::from_utf16_lossy`).

**Alternative écartée** : `encoding_rs` — son `Encoding::encode` suit le standard WHATWG :
encoder avec le label « UTF-16BE » renvoie les octets ASCII tels quels pour un texte
100 % ASCII (fast-path « borrowable »), ce qui corrompt silencieusement le fichier.
Piège rencontré et documenté par un test de roundtrip.

**Justification**
- La plupart des pertes de données viennent d'un mauvais encodage ou d'une EOL
  modifiée silencieusement : les rendre **visibles et explicites** élimine cette
  classe de bugs.
- UTF-8 par défaut : standard de fait, interopérable.

## 6. Environnement de développement : conteneur Podman rootless

**Choix** : tout le toolchain vit dans une image `Containerfile` (Ubuntu 24.04) :
**toolchain Rust (rustup)**, `appimagetool`, `xvfb`, `cargo-llvm-cov`, clippy/rustfmt.
Le poste hôte n'a besoin que de **Podman**. Dépôt monté sur `/workspace` avec
`--userns=keep-id` (les fichiers créés dans le conteneur appartiennent à l'utilisateur
hôte).

**Justification**
- **Reproductibilité** : même image pour le dev local et la CI Linux ; l'AppImage est
  construite *dans* le conteneur, depuis un binaire autonome.
- **Hôte minimal** : aucune installation de Rust/Qt sur le poste de dev ; Podman
  rootless ne requiert aucun privilège.
- **Tests headless** : logique testée avec `cargo test` sans écran ; l'UI egui peut
  être exercée en test via le contexte egui de test (pas besoin d'xvfb pour la
  logique, xvfb reste utile pour un smoke test UI).

**Alternative écartée** : installation native des dépendances sur l'hôte — non
reproductible et polluante.

**Risque retenu** : premier lancement un peu long (build de l'image + toolchain) ;
mitigé par `check-image-freshness.sh` et un cache Podman.

## 7. Distributions : AppImage (Linux) + ZIP portable (Windows, critère) + NSIS en option

**Choix Linux** : **AppImage** via `appimagetool` (ou AppImageBuilder) appliqué au
binaire Rust autonome — format exigé, un seul fichier, fonctionne sur la plupart des
distributions. Recette reproductible dans le conteneur Podman.

**Choix Windows** : **ZIP portable** `blocnote-windows-x64.zip` (dossier dézippé,
`blocnote.exe` lançable tel quel, aucune installation, aucune écriture hors du
dossier) — **critère exigé** ; installateur NSIS en option pour l'intégration
menu démarrer/désinstallation.

**Justification**
- Binaire Rust autonome ⇒ les deux formats sont triviaux et fiables (pas de DLL à
  embarquer comme avec Qt).
- La cross-compilation `x86_64-pc-windows-gnu` depuis Linux peut permettre une CI
  unique ; sinon build natif sur runner `windows-latest`.

**Alternatives écartées** : Flatpak/Snap (hors cible : AppImage exigé) ; MSIX
(store-centric, complexe) ; embarquement de GTK dans l'AppImage (casse les portails
système, cf. retour d'expérience `screenshot`).

## 8. CI GitHub Actions + releases sur tags `v*`

**Choix** : à chaque push/PR → `cargo test` + clippy/fmt + build avec artefacts
téléchargeables ; à chaque tag `v*` → release GitHub automatique (AppImage + ZIP
Windows + NSIS + sommes SHA-256).

**Justification** : livrables reproductibles et traçables, zéro étape manuelle.

## 9. Confidentialité : 100 % local, aucun réseau

**Choix** : aucune télémétrie, aucune mise à jour automatique forcée, aucun appel
réseau requis par l'application.

**Justification** : un éditeur manipule des documents personnels ; « zéro appel réseau »
est une garantie forte et auditable (aucun code réseau dans le binaire). Les mises à
jour se font par téléchargement manuel de l'AppImage/ZIP.

## 10. Licence GPL-3.0

**Choix** : GPL-3.0 (fichier `LICENSE` à la racine).

**Justification** : copyleft cohérent avec l'esprit « outil personnel ouvert » ;
totalement compatible avec l'écosystème Rust (crates usuelles en MIT/Apache-2.0).

## 11. Fichiers volumineux : seuil + mode lecture seule

**Choix** : au-delà d'un seuil configurable (~50 Mo), proposition de chargement
partiel ou d'ouverture en lecture seule.

**Justification** : même avec `ropey`, le rendu d'egui n'est pas fait pour des
centaines de Mo ; mieux vaut avertir et borner que de freezer.

## 12. Nom « BlocNote »

**Choix** : nom retenu **BlocNote** ; dossiers de config `blocnote` (Linux) /
`BlocNote` (Windows).

**Justification** : nom court, mémorable. À l'initialisation du dépôt, vérifier la
disponibilité (dépôt Git, domaine, antériorité de marque) avant de figer les
identifiants publics (AppImage, `.desktop`, paquet Windows).

## 13. Historique de la décision de stack

1. 2026-12-12 : stack initial acté = Qt 6 + C++.
2. 2026-12-12 : comparaison avec Rust rédigée (`docs/03-comparaison-avec-rust.md`).
3. 2026-12-12 : **décision révisée — Rust (egui) retenu**, pour la sûreté mémoire,
   l'AppImage autonome, le ZIP Windows trivial et la cross-compilation possible.
