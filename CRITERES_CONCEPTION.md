# Éditeur de texte multi-plateforme — Critères de conception

- **Version** : 1.0 (brouillon)
- **Date** : 2026-12-12
- **Cibles** : Linux x86_64 (distribution **AppImage**), Windows 10/11 x86_64
- **Principe directeur** : un éditeur simple, fiable, **persistant par défaut** (aucune perte de données)
- **Justification détaillée de chaque choix** : voir `docs/02-choix-de-conception.md`

---

## 1. Vision et périmètre

Éditeur de texte brut multi-onglets, dans l'esprit de Notepad++ mais volontairement plus simple.

**Dans le périmètre v1 :**
- édition multi-onglets de fichiers texte
- recherche / remplacement
- gestion des encodages et des fins de ligne
- persistance de session et autosauvegarde

**Hors périmètre v1 :**
- plugins, macros avancées, édition collaborative, FTP/réseau
- coloration syntaxique riche (une coloration légère, extensible, est visée)

## 2. Principes directeurs

1. **Zéro perte de données** : la persistance est le comportement par défaut, pas une option.
2. **Simplicité** : courbe d'apprentissage quasi nulle, comportements attendus (Ctrl+O, Ctrl+S, Ctrl+F…).
3. **Rapidité** : démarrage et édition réactifs, même sur des fichiers de plusieurs dizaines de Mo.
4. **Portabilité** : un seul code source pour Linux et Windows, distributions natives pour chaque OS.
5. **Maintenabilité** : noyau testable indépendamment de l'interface graphique.

## 3. Stack technique (recommandation)

| Couche | Choix retenu | Justification |
|---|---|---|
| Langage / GUI | **Rust + egui** | 100 % Rust, cross-plateforme, binaire autonome (AppImage léger, ZIP Windows trivial), sûreté mémoire ; Slint en alternative si besoin d'un rendu plus « natif » |
| Composant d'édition | `egui::TextEdit` multiligne (v1, undo/redo intégré) ; `egui_code_editor` ou custom `ropey` + `syntect` en v1.1 | Léger ; les fichiers au-delà du seuil passent en lecture seule |
| Build | **Cargo** (workspace `crates/`) | Standard Rust, cross-compilation possible, CI simple |
| CI/CD | GitHub Actions | Builds Linux + Windows automatisés à chaque tag |
| Distribution Linux | **AppImage** via `appimagetool` (ou AppImageBuilder) | Format demandé ; binaire Rust autonome = AppImage petit et fiable (toolchain éprouvé dans ce workspace, projet `screenshot`) |
| Distribution Windows | **ZIP portable** `blocnote-windows-x64.zip` (critère exigé) + installateur NSIS en option | L'installation Windows doit être possible en ZIP : un `.exe` autonome dans un dossier dézippable suffit |
| Traductions | `fluent-rs` (fichiers `.ftl`), FR + EN en v1 | |

**Choix acté (2026-12-12, révisé le même jour) : Rust (egui).** Le stack Qt 6/C++ a été évalué puis écarté (AppImage alourdi par Qt et ses plugins, pas de cross-compilation simple vers Windows) — comparatif détaillé dans `docs/03-comparaison-avec-rust.md`.

## 4. Persistance par défaut (critère central)

Tout ce qui suit est **activé par défaut** et désactivable uniquement par option explicite :

1. **Session persistante** : au démarrage, l'application rouvre automatiquement les fichiers ouverts à la fermeture précédente, avec pour chacun : position du curseur, sélection, encodage utilisé, état des onglets.
   - Stockage : fichier JSON dans le répertoire de configuration utilisateur (`$XDG_CONFIG_HOME/blocnote/session.json` sur Linux, `%APPDATA%\BlocNote\session.json` sur Windows).
2. **Autosauvegarde périodique** : les buffers modifiés sont écrits toutes les N secondes (30–60 s par défaut) dans un répertoire de secours (`~/.local/share/blocnote/autosave/`, `%LOCALAPPDATA%\BlocNote\autosave\`). En cas de crash, ces fichiers sont proposés à la réouverture.
3. **Écriture atomique** : sauvegarde via fichier temporaire + renommage, afin de ne jamais laisser un fichier partiellement écrit. Les permissions et le propriétaire du fichier original sont préservés.
4. **Protection à la fermeture** : si des modifications non enregistrées existent, une boîte de dialogue propose Enregistrer / Ne pas enregistrer / Annuler.
5. **Détection de modification externe** : si un fichier ouvert est modifié sur le disque par un autre programme, l'utilisateur est averti et peut recharger.
6. **Récupération après crash** : au prochain lancement, comparaison entre la session enregistrée et les fichiers d'autosave ; restauration des contenus les plus récents.

## 5. Modèle de document et fonctionnalités d'édition

- **Onglets** : ouvrir/fermer (avec protection si modifié), réordonner par glisser-déposer, fermer tout, rouvrir le dernier fermé.
- **Fichiers** : nouveau, ouvrir (dialogue natif + support des fichiers passés en argument en ligne de commande), enregistrer, enregistrer sous, enregistrer tout.
- **Types de fichiers par extension** (py, json, c, c++, java, xml, html, css, js, …) : filtres dans « Enregistrer sous… », extension par défaut ajoutée si absente, type affiché dans la barre d'état.
- **Coloration syntaxique légère** : syntect (via egui_extras) + layouter custom du TextEdit, selon le type détecté ; thème clair/sombre ; désactivée au-delà de 2 Mo.
- **Recherche / remplacement** : dans le document courant (Ctrl+F / Ctrl+H), option expression régulière, recherche dans tous les onglets ouverts.
- **Encodages** : UTF-8 par défaut (sans BOM), détection du BOM à l'ouverture, conversion et ré-encodage via le menu, encodage courant affiché dans la barre d'état.
- **Fins de ligne** : détection à l'ouverture, affichage et conversion LF / CRLF / CR depuis la barre d'état.
- **Édition** : annuler/rétablir multi-niveaux par document (Ctrl+Z / Ctrl+Y), indentation en espaces ou tabulations (taille configurable), surlignage de la ligne courante, numéros de ligne, retour à la ligne automatique optionnel.
- **Coloration syntaxique légère** : liste de définitions simples et extensibles (ex : `.txt` sans coloration, quelques langages courants), désactivable.
- **Fichiers volumineux** : au-delà d'un seuil configurable (ex. 50 Mo), proposition de chargement partiel ou mode lecture seule, afin de préserver la réactivité.

## 6. Architecture logicielle

Workspace Cargo : séparation stricte entre le **noyau** (crate `core`, indépendant de egui, donc testable avec `cargo test`) et la **GUI** (crate `gui`) :

```
crates/
├── core/            # bibliothèque blocnote-core, sans dépendance GUI : Document, encodage, EOL, undo, SessionManager, AutosaveManager, ConfigManager
└── gui/             # binaire blocnote (egui) : fenêtre principale, onglets, boîtes de dialogue, barre de statut
```

- `Document` : contenu (`String` en v1, `ropey` prévu en v1.1 pour les très gros fichiers), métadonnées (chemin, encodage, EOL), drapeau "modifié" ; undo/redo assuré par le composant d'édition.
- `SessionManager` : sérialisation/restauration de la session (`serde_json`).
- `AutosaveManager` : timer d'autosauvegarde + récupération après crash.
- `ConfigManager` : préférences utilisateur (JSON via le crate `dirs` : XDG / %APPDATA%).
- Les I/O lourdes (recherche multi-fichiers, chargement de gros fichiers) tournent hors du thread UI (threads std + canaux `mpsc`).

## 7. Expérience utilisateur (GUI) — inspirée de Notepad++

- **Barre de menus** (Fichier / Édition / Recherche / Affichage / Aide) avec raccourcis affichés.
- **Barre d'outils à icônes** avec infobulles : nouveau, ouvrir, enregistrer, enregistrer tout, annuler/rétablir, couper/copier/coller, rechercher.
- **Onglets** en haut : nom du fichier, `●` si modifié, `⟳` si récupéré après crash ; fermeture par `×` ou clic milieu ; bouton `+` ; navigation Ctrl+Tab / Ctrl+Maj+Tab.
- **Barre d'état** en bas : Ln/Col, taille en octets, encodage (modifiable), fin de ligne (modifiable), INS, 🔒 lecture seule, message d'état.
- **Panneau latéral de recherche/remplacement** (Ctrl+F / Ctrl+H) : options casse et regex, remplacement global, recherche dans tous les onglets.
- **Thème clair par défaut** (style Notepad++), thème sombre dans Affichage ; zoom Ctrl++ / Ctrl+- / Ctrl+0.
- Fenêtre « À propos » ; confirmations avant fermeture/onglet avec modifications non enregistrées.
- Raccourcis standards (Ctrl+N/O/S, Ctrl+Maj+S, Ctrl+W, Ctrl+Q…) ; navigation 100 % clavier possible.
- Internationalisation FR/EN ; accessibilité : contrastes suffisants, zoom, focus clavier visible.

## 8. Qualité et tests

- **Tests unitaires** du noyau avec `cargo test` (encodage/BOM via `encoding_rs`, conversion EOL, pile undo, sérialisation de session `serde`, autosave) — couverture visée ≥ 70 % sur `core/` (`cargo llvm-cov`).
- **Scénarios critiques** testés au niveau noyau : ouvrir → modifier → fermer → rouvrir (vérifier la restauration de session), crash simulé (vérifier la récupération autosave).
- **Fuzzing** optionnel de la couche encodage/EOL avec `cargo-fuzz`.
- Lint et formatage automatiques : `clippy` (pedantic) + `rustfmt --check`, en CI.

## 9. Build, CI/CD et distribution

- **Cargo** (workspace `crates/core` + `crates/gui`), profil `release` optimisé (`lto = true`, `strip = true`).
- **Environnement de développement : conteneur Podman (rootless)** — le seul prérequis sur le poste hôte est Podman.
  - `Containerfile` (base Ubuntu 24.04) embarque : **toolchain Rust (rustup)**, `appimagetool` (génération AppImage ; AppImageBuilder en option), `xvfb` (tests UI headless), `cargo-llvm-cov`, clippy / rustfmt.
  - Le dépôt est monté sur `/workspace` (`podman run --userns=keep-id`) : on édite sur l'hôte, on compile/teste/packague dans le conteneur.
  - Scripts à la racine (`scripts/`) :
    - `dev-shell.sh` : shell interactif dans le conteneur (l'image est construite au premier lancement) ;
    - `test.sh` : `cargo test` (+ couverture `cargo llvm-cov`) ;
    - `lint.sh` : `cargo clippy -- -D warnings` + `cargo fmt --check` ;
    - `build-appimage.sh` : produit `dist/blocnote-x86_64.AppImage` + `.sha256` **depuis le conteneur** (build reproductible, binaire autonome) ;
    - `check-image-freshness.sh` : vérifie si l'image de dev est à jour (`--update` pour la reconstruire).
- **CI GitHub Actions** :
  - job Linux (ubuntu-latest) : `cargo build --release`, génération de l'**AppImage** (`appimagetool` sur le binaire autonome), vérification que l'AppImage se lance (`--appimage-extract-and-run` ou conteneur de test),
  - job Windows (runner `windows-latest`, ou cross-compilation `x86_64-pc-windows-gnu` depuis Linux) : binaire `.exe` + **ZIP portable** `blocnote-windows-x64.zip` (livrable à part entière, testé tel quel) + installateur **NSIS** en option.
- Releases : versionnage sémantique, changelog, artefacts publiés sur les releases GitHub à chaque tag `v*` (AppImage + ZIP Windows + NSIS + `.sha256`).
- Signature de code en v1.1 (certificat Windows ; l'AppImage Linux peut être signé mais ce n'est pas requis).

## 10. Sécurité et confidentialité

- **Aucune connexion réseau requise** : pas de télémétrie, pas de mise à jour automatique forcée (vérification manuelle en option).
- Aucun code exécuté depuis les fichiers ouverts.
- Toutes les écritures (session, autosave, préférences) limitées au répertoire utilisateur.
- Écriture atomique pour éviter la corruption de fichiers (cf. §4).

## 11. Budgets de performance

| Critère | Objectif |
|---|---|
| Démarrage à froid (session vide) | < 1 s |
| Démarrage avec restauration de session (10 onglets) | < 2 s |
| Ouverture d'un fichier de 10 Mo | < 500 ms |
| Mémoire (10 onglets de fichiers moyens) | < 100 Mo |
| Recherche dans 100 fichiers | < 2 s |

## 12. Organisation du dépôt

```
├── Containerfile / .containerignore   # image de dev Podman (toolchain Rust, appimagetool, xvfb...)
├── Cargo.toml / Cargo.lock          # workspace
├── scripts/           # dev-shell.sh, test.sh, lint.sh, build-appimage.sh, check-image-freshness.sh
├── crates/
│   ├── core/          # lib blocnote-core : Document, encodages, session, autosave, config (testable sans GUI)
│   └── gui/           # binaire blocnote (egui) : fenêtre principale, onglets, dialogues
├── resources/         # icônes, traductions (.ftl), thèmes
├── packaging/
│   ├── linux/         # AppImage : fichier .desktop, icônes, recette appimagetool/AppImageBuilder
│   └── windows/       # script NSIS + script de production du ZIP portable
├── tests/             # tests d'intégration (noyau + scénarios de persistance)
├── dist/              # artefacts générés (gitignored)
└── docs/              # ces documents, guide utilisateur, changelog
```

## 13. Critères d'acceptation (Definition of Done v1.0)

- [ ] Le build Linux x86_64 produit un **AppImage** fonctionnel, testé sur au moins Ubuntu, Debian et Fedora récents.
- [ ] Le build Windows produit un exécutable et un **ZIP portable** `blocnote-windows-x64.zip` fonctionnel sans installation (dossier dézippé, `blocnote.exe` directement lançable) ; installateur NSIS en option.
- [ ] L'environnement de dev conteneurisé fonctionne : `scripts/dev-shell.sh`, `scripts/test.sh` (headless) et `scripts/build-appimage.sh` produisent l'AppImage depuis le conteneur Podman, sans rien installer d'autre que Podman sur l'hôte.
- [ ] Après fermeture normale **ou crash**, la session (fichiers ouverts, curseur, modifications non enregistrées via l'autosave) est restaurée au lancement suivant.
- [ ] Aucun scénario testé ne provoque de perte de modification non enregistrée.
- [ ] UTF-8 par défaut, détection BOM, conversions d'encodage et de fins de ligne correctes.
- [ ] Recherche / remplacement fonctionnel, y compris dans tous les onglets.
- [ ] Tests unitaires ≥ 70 % de couverture sur le noyau ; CI verte sur Linux et Windows.
- [ ] Documentation utilisateur en FR et EN.

---

## 14. Décisions actées (2026-12-12)

| Décision | Choix retenu |
|---|---|
| Stack | **Rust** — workspace Cargo (`core` lib + `gui` egui, `egui::TextEdit` multiligne en v1) ; Qt 6/C++ évalué et écarté (voir `docs/03-comparaison-avec-rust.md`) |
| Licence | **GPL-3.0** (fichier `LICENSE` à la racine du dépôt) |
| Nom du logiciel | **BlocNote** — chemins de config en minuscules (`blocnote` sur Linux, `BlocNote` sur Windows) |
| Périmètre v1 | Celui du §1, tel quel (MVP : multi-onglets, recherche/remplacement, encodages/EOL, persistance par défaut) |
| Environnement de développement | **Conteneur Podman rootless** (`Containerfile` + `scripts/`) — seul prérequis sur le poste hôte : Podman ; build AppImage réalisé dans le conteneur |
| Distribution Windows | Installateur NSIS **+ ZIP portable** `blocnote-windows-x64.zip` (critère : installation possible en ZIP, mode portable) |

## 15. Prochaines étapes proposées

1. Nom retenu : **BlocNote** — à utiliser pour le binaire, l'AppImage, le fichier `.desktop` et les dossiers de config. (À l'initialisation du dépôt, vérifier la disponibilité du nom : dépôt Git, nom de domaine, éventuelle antériorité de marque.)
2. Initialiser le squelette du dépôt : arborescence du §12, workspace `Cargo.toml`, `LICENSE` (GPL-3.0), `.gitignore`.
3. Implémenter le noyau `crates/core/` en Rust (Document sur `ropey`, encodage/EOL via `encoding_rs`, SessionManager / AutosaveManager / ConfigManager via `serde` + `dirs`) avec tests unitaires `cargo test`.
4. Implémenter la GUI minimale `crates/gui/` (egui + onglets) branchée sur le noyau.
5. Mettre en place l'environnement de dev conteneurisé (`Containerfile` Rust, `scripts/dev-shell.sh`, `test.sh`, `lint.sh`, `build-appimage.sh`) puis le packaging AppImage (`packaging/linux/`).
6. Mettre en place la CI GitHub Actions (build Linux + AppImage ; build Windows + ZIP portable + NSIS) et les releases sur tags `v*`.
