# BlocNote — Comparaison du stack Qt 6 / C++ avec Rust

Document de comparaison : pour chaque critère de conception, on confronte le stack
initialement envisagé (Qt 6 + C++) avec une implémentation en **Rust**. Élément
concret à l'appui : le projet `screenshot` de ce workspace est déjà en Rust et produit
un AppImage (`AppImageBuilder.yml` + `appimagetool`), ce qui prouve la viabilité du
toolchain Rust → AppImage dans notre environnement.

**Décision actée (2026-12-12) : Rust est retenu** (voir §4).

---

## 1. Tableau comparatif synthétique

| Critère | Qt 6 + C++ | Rust | Avantage |
|---|---|---|---|
| GUI desktop « classique » (menus natifs, dialogues natifs) | Natif et mature (Qt Widgets) | egui / iced / Slint : UI custom, pas de menus natifs OS ; gtk4-rs natif Linux (utilisé par `screenshot`) mais moins naturel sur Windows | **Qt** |
| Composant d'édition prêt à l'emploi | `QPlainTextEdit` : undo/redo multi-niveaux, gros fichiers, numéros de ligne | À assembler : `ropey` (texte) + widget egui + `syntect` (coloration) ; `egui_code_editor` existe | **Qt** |
| Performance / mémoire | Excellente (natif, pas de GC) | Excellente, + sûreté mémoire (pas de corruption mémoire ⇒ moins de risques sur les fichiers ouverts) | **Rust** (légèrement) |
| Taille du binaire / AppImage | Qt à embarquer : AppImage volumineux, plugins platform à gérer | Binaire quasi autonome : AppImage petit et fiable | **Rust** |
| Génération AppImage (Linux x86_64) | `linuxdeploy` + `appimagetool` (capricieux avec les plugins Qt) | `appimagetool` / `AppImageBuilder` sur un binaire autonome — éprouvé ici (`screenshot`) | **Rust** |
| Windows en ZIP portable | ZIP + DLL Qt à embarquer, build sur runner Windows | Un `.exe` (éventuellement + 2–3 DLL) dans un ZIP : trivial ; cross-compilation Linux→Windows possible (`x86_64-pc-windows-gnu`) | **Rust** |
| Cross-compilation / CI unique | Qt6 cross-compile (MXE) complexe et fragile | `cargo build --target x86_64-pc-windows-gnu` fonctionne raisonnablement | **Rust** |
| Persistance (session JSON, autosave, XDG) | Qt JSON + QStandardPaths | `serde_json` + crate `dirs` + `tempfile` : équivalent, très naturel | **Équivalent** |
| Écriture atomique / intégrité fichiers | À coder (QFile + rename) | `std::fs` + `tempfile` : idiomatique, moins d'erreurs | **Rust** (légèrement) |
| Tests | Qt Test (QTest) + unitaires C++ | `cargo test` natif, fuzz possible (`cargo-fuzz`) | **Rust** |
| Écosystème « éditeur de texte » | Très mature (Notepad++, Kate, KDevelop… en Qt) | Aucun éditeur complet mature en pur Rust desktop ; des briques existent | **Qt** |
| Courbe d'apprentissage | C++/Qt : moyenne/élevée | Rust : borrow checker ; GUI egui/Slint encore jeune | **Qt** (GUI desktop) |
| Licence | GPL-3.0 compatible (Qt sous GPL) | Crates MIT/Apache-2.0 + applicatif GPL-3.0 : aucun souci | **Équivalent** |

## 2. Détail par axe de conception

### 2.1 GUI
- **Qt 6 / C++** : menus natifs, boîtes de dialogue fichiers/options natives,
  thèmes OS, accessibilité native — l'expérience attendue pour un « Notepad++ plus
  simple ».
- **Rust** : pistes réalistes :
  - **egui** (immediate mode, 100 % Rust) : très simple et portable, binaire
    autonome, mais UI entièrement custom (menus, dialogues à redessiner) ;
  - **Slint** : UI déclarative `.slint`, moteur léger, rendu proche du natif,
    bindings Rust de qualité — bon compromis, écosystème plus jeune ;
  - **iced** : architecture Elm, cross-platform, rendu wgpu ;
  - **gtk4-rs** : natif Linux (choix de `screenshot`), moins naturel sur Windows, et
    l'AppImage doit s'appuyer sur le GTK du système hôte (on n'embarque pas GTK).

### 2.2 Composant d'édition et gros fichiers
- **Qt** : `QPlainTextEdit` gère nativement les dizaines de Mo avec undo/redo ; le
  critère « 10 Mo en < 500 ms » est atteignable sans effort.
- **Rust** : à composer : `ropey` (texte en corde, efficace) + widget de rendu egui +
  `syntect` (coloration), ou `egui_code_editor` directement. Le rendu de très gros
  fichiers demande de la virtualisation des lignes.

### 2.3 Distribution (AppImage + ZIP Windows)
- **Qt** : AppImage via linuxdeploy/appimagetool — fonctionne mais embarque Qt et ses
  plugins ; Windows : build natif sur runner CI, NSIS + ZIP avec les DLL Qt.
- **Rust** : binaire autonome ⇒ AppImage petit et robuste (preuve : `screenshot`) ;
  ZIP Windows = le dossier avec l'`.exe` ; cross-compilation possible depuis Linux.

### 2.4 Persistance par défaut (critère central)
- Mécanismes identiques des deux côtés (session JSON, autosave périodique, écriture
  atomique, XDG/%APPDATA%).
- **Rust gagne légèrement** sur la sûreté : pas de pointeurs nus ⇒ moins de bugs de
  corruption mémoire sur les buffers ouverts, ce qui colle au principe « zéro perte
  de données ».

### 2.5 Tests et qualité
- Qt Test + QTest (headless via xvfb) côté C++ ; `cargo test` + fuzz côté Rust.

## 3. Quand choisir Rust plutôt que Qt 6 / C++ ?

Rust est supérieur si :
1. la priorité est un **AppImage petit et fiable** et un **ZIP Windows trivial**
   (voire une CI unique cross-compilée) plutôt qu'un rendu « desktop natif » ;
2. l'UI visée est un **outil moderne custom** (style egui/Slint) plutôt qu'un clone
   de Notepad++ avec menus natifs ;
3. on accepte d'**assembler le composant d'édition** (ropey + syntect) et de viser
   des fichiers < quelques dizaines de Mo sans virtualisation poussée.

Qt 6 / C++ est supérieur si :
1. on veut des **menus/dialogues natifs** et l'expérience Notepad++ exacte ;
2. on veut un **composant d'édition prêt à l'emploi** avec undo/redo et gros
   fichiers ;
3. la v1 doit sortir vite avec le moins de code « maison » possible.

## 4. Décision actée (2026-12-12)

**Rust est retenu pour BlocNote** : workspace Cargo (`crates/core` + `crates/gui`),
GUI **egui** (`egui::TextEdit` multiligne en v1 ; `egui_code_editor` / `ropey` +
`syntect` en v1.1), AppImage via `appimagetool` (toolchain éprouvé dans ce workspace
avec `screenshot`), **ZIP portable Windows** (critère exigé) + NSIS en option,
environnement de dev en conteneur Podman rootless.

Motivations retenues : sûreté mémoire (cohérente avec « zéro perte de données »),
binaire autonome (AppImage petit et fiable, ZIP Windows trivial), cross-compilation
possible, chaîne qualité native (`cargo test`, clippy, `cargo-fuzz`).

Qt 6 / C++ reste documenté comme alternative évaluée : à reconsidérer uniquement si
l'on exigeait des **menus natifs OS** ou un composant d'édition « prêt à l'emploi »
type `QPlainTextEdit` — au prix d'un AppImage alourdi par Qt et d'aucune
cross-compilation simple vers Windows. Si egui se révèle trop limité pour les onglets
et menus en v1, **Slint** est la première alternative à évaluer.
