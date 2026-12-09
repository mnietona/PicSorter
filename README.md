<p align="center">
  <img src="public/icon.svg" width="112" alt="PicSorter" />
</p>

<h1 align="center">PicSorter</h1>

<p align="center"><strong>Vos photos et vidéos, triées par leur vraie date. Sans en perdre une seule.</strong></p>

<p align="center">
  <a href="../../releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/VOTRE_UTILISATEUR/PicSorter?label=t%C3%A9l%C3%A9charger&color=f59e0b"></a>
  <a href="../../actions/workflows/release.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/VOTRE_UTILISATEUR/PicSorter/release.yml?label=build"></a>
  <img alt="Plateformes" src="https://img.shields.io/badge/macOS%20%7C%20Windows-lightgrey">
  <img alt="Tauri v2" src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-moteur%20natif-b7410e?logo=rust">
  <img alt="Licence MIT" src="https://img.shields.io/badge/licence-MIT-green">
</p>

> **English summary** — PicSorter is a free desktop app (macOS & Windows) that sorts every photo and video from an old hard drive, USB stick, SD card or Google Takeout archive into a clean `Year / MM - Month` tree, using the **real capture date** (EXIF, video metadata, Takeout JSON, XMP, file/folder names — never the file-system date). Exact duplicates are detected with BLAKE3 and isolated, burst shots are kept with `_1`, `_2` suffixes, nothing is ever overwritten or silently deleted, and a CSV audit report is written. Copy mode and dry-run are built in. The UI is available in French and English, light and dark.

![PicSorter — mode sombre](docs/screenshots/picsorter-dark.png)

## Sommaire
- [Pourquoi PicSorter ?](#pourquoi-picsorter-)
- [Fonctionnalités](#fonctionnalités)
- [Captures d'écran](#captures-décran)
- [Installation](#installation)
- [Utilisation](#utilisation)
- [Comment la date est choisie](#comment-la-date-est-choisie)
- [Compiler soi-même](#compiler-soi-même)
- [Architecture technique](#architecture-technique)
- [Publier une release](#publier-une-release)

## Pourquoi PicSorter ?
Vieux disques durs, clés USB, cartes SD, exports Google Takeout… Les photos s'y accumulent avec des noms illisibles, des dates de fichier faussées par chaque copie, et des doublons partout. PicSorter range **tout** proprement, en lisant la vraie date de prise de vue, et ne prend aucun risque avec vos fichiers :

- **Mode Copie par défaut** : la source n'est jamais modifiée (idéal pour un disque fatigué).
- **Simulation** en un clic : voyez le résultat complet avant d'écrire quoi que ce soit.
- **Jamais d'écrasement**, **jamais de suppression silencieuse**, **rapport CSV** de chaque fichier.

## Fonctionnalités
| | |
|---|---|
| 🔍 **Détection universelle** | Magic bytes (`infer`) + extensions : JPEG, PNG, HEIC/HEIF, WebP, AVIF, GIF, BMP, TIFF, PSD, RAW (CR2, CR3, NEF, ARW, DNG, ORF, RW2, RAF…), MP4, MOV, MKV, AVI, 3GP, WMV, FLV, MTS, M4V… même avec une extension absente, en majuscules ou erronée. |
| 📅 **Vraie date** | EXIF `DateTimeOriginal` / `DateTimeDigitized`, `CreationTime` vidéo, JSON Takeout, XMP, nom de fichier, nom de dossier. |
| 🧩 **Google Takeout** | `.json`, `.supplemental-metadata.json` et toutes ses troncatures, noms longs tronqués, `photo(1).jpg` ↔ `photo.jpg(1).json`, `photo-modifié.jpg` / `-edited`, Live Photos. |
| 👯 **Doublons** | Regroupement par taille puis hash **BLAKE3** : un seul exemplaire classé, les copies vont dans `_Doublons/` (ou restent en place). |
| 📸 **Rafales** | Même seconde, contenu différent → `2022-08-14_16-22-05.jpg`, `…_1.jpg`, `…_2.jpg`. |
| 🧹 **Anti-polluants** | Fichiers système ignorés (`.DS_Store`, `._*`, `Thumbs.db`, `desktop.ini`, `$RECYCLE.BIN`, `.Trashes`, `.Spotlight-V100`, `.fseventsd`…) ; images < 15 Ko (caches, icônes) dans `_Miniatures_Ignorees/`. |
| 🛡️ **Résilience** | Fichiers illisibles ou corrompus journalisés et copiés dans `_Erreurs/` sans interrompre le tri ; bouton **Arrêter** à tout moment ; copies partielles nettoyées. |
| 📊 **Tableau de bord** | Progression, fichiers/s, Mo/s, temps restant, 5 compteurs, aperçu de l'arborescence, journal filtrable. |
| 🌍 **Confort** | Thème clair/sombre, français/anglais, préréglages en 1 clic, glisser-déposer. |

### Arborescence produite
```
Destination/
├── 2019/
│   └── 07 - Juillet/
│       ├── 2019-07-14_12-26-40.png
│       └── 2019-07-14_12-26-40_1.png
├── 2022/
│   └── 08 - Août/
│       ├── 2022-08-14_16-22-05.jpg
│       └── 2022-08-14_16-22-05_1.jpg      ← rafale
├── _Sans_Date/{Images,Videos}/            ← aucune date fiable, nom d'origine conservé
├── _Doublons/                             ← copies exactes
├── _Miniatures_Ignorees/                  ← images < 15 Ko
├── _Erreurs/                              ← fichiers illisibles / corrompus
└── rapport_tri.csv                        ← audit complet
```

## Captures d'écran
*Captures réelles de l'interface compilée (navigateur headless), sur le résultat d'un vrai tri de fichiers de test.*

| Mode clair | Journal détaillé (sombre) |
|---|---|
| ![Mode clair](docs/screenshots/picsorter-light.png) | ![Journal](docs/screenshots/picsorter-log-dark.png) |
| **English UI** | **Écran d'accueil** |
| ![English](docs/screenshots/picsorter-english-light.png) | ![Accueil](docs/screenshots/picsorter-home-light.png) |

## Installation
Téléchargez la dernière version dans **[Releases](../../releases/latest)** :

| Système | Fichier |
|---|---|
| macOS 10.15+ (Apple Silicon **et** Intel) | `PicSorter_x.y.z_universal.dmg` |
| Windows 10/11 | `PicSorter_x.y.z_x64-setup.exe` (recommandé) ou `PicSorter_x.y.z_x64_en-US.msi` |

### macOS — premier lancement (Gatekeeper)
L'application n'est pas signée par un compte développeur Apple payant :
1. Ouvrez le `.dmg` et glissez **PicSorter** dans **Applications**.
2. Dans Applications, faites **clic droit (ou Ctrl+clic) → Ouvrir**, puis confirmez **Ouvrir**.
3. Si macOS indique que l'app « est endommagée », exécutez une fois dans le Terminal :
   ```bash
   xattr -dr com.apple.quarantine /Applications/PicSorter.app
   ```
4. Lors du premier tri d'un disque externe, autorisez l'accès aux fichiers si macOS le demande.

### Windows — SmartScreen
Au premier lancement, Windows SmartScreen peut afficher « Windows a protégé votre ordinateur » : cliquez sur **Informations complémentaires → Exécuter quand même**.

## Utilisation
1. Choisissez un **préréglage** (*Disque dur / Clé USB*, *Google Takeout*, *Carte SD*).
2. **Glissez-déposez** le dossier source puis le dossier de destination (ou *Parcourir…*).
3. Activez **Simulation** pour prévisualiser, puis **Lancer le tri**.
4. Consultez l'**aperçu de l'arborescence** et le **journal**, puis **Ouvrir le dossier trié**.

Le rapport `rapport_tri.csv` (UTF-8, séparateur `;`, s'ouvre directement dans Excel/Numbers/LibreOffice) contient : source, destination, date retenue, source de la date, hash BLAKE3, statut, type, taille, message.

## Comment la date est choisie
Cascade stricte, la première source valide l'emporte (année entre 1970 et l'année courante + 1) :
1. **Métadonnées embarquées** (`nom-exif`) : `DateTimeOriginal`, `DateTimeDigitized`/`CreateDate` ; `CreationTime` des vidéos (UTC converti en heure locale).
2. **Fichiers compagnons** : JSON Google Takeout (`photoTakenTime`, puis `creationTime`), puis `.xmp`.
3. **Nom du fichier** (`IMG_20220814_162205`, `PXL_…`, `VID-20220814-WA0001`, `2022-08-14 16.22.05`…) puis **nom du dossier** (`2019-07-14 Vacances`, `2019/07`, `Photos from 2019`).
4. Sinon → `_Sans_Date/`. **La date système du fichier (mtime/ctime) n'est jamais utilisée.**

## Compiler soi-même
Prérequis : [Node.js 20+](https://nodejs.org), [Rust stable](https://rustup.rs), et les [prérequis Tauri](https://v2.tauri.app/start/prerequisites/) (Xcode Command Line Tools sur macOS, WebView2 + MSVC Build Tools sur Windows).

```bash
npm install
npm run tauri dev          # développement avec rechargement à chaud
npm run tauri build        # installateur pour votre système
```

Tests et qualité :
```bash
cd src-tauri
cargo test                 # 30+ tests unitaires et d'intégration du moteur
cargo clippy --all-targets
cargo run --release --example cli -- <source> <destination> --dry-run   # moteur en ligne de commande
```

## Architecture technique
```
PicSorter/
├── src/                        # Frontend React 19 + TypeScript strict + Tailwind CSS 4
│   ├── App.tsx                 # mise en page, état, événements de progression, glisser-déposer
│   ├── i18n.ts                 # français / anglais
│   ├── lib/api.ts              # pont typé vers les commandes Tauri (+ mode démo navigateur)
│   └── components/             # PresetBar, FolderDrop, OptionsPanel, Dashboard, TreePreview, LogView
└── src-tauri/                  # Backend Rust (Tauri v2)
    └── src/
        ├── commands.rs         # start_sort, cancel_sort (AtomicBool), inspect_path
        └── engine/
            ├── scan.rs         # walkdir + exclusions système + magic bytes (infer)
            ├── dates.rs        # cascade de dates (nom-exif, JSON, XMP, regex)
            ├── takeout.rs      # appariement des sidecars Google Takeout
            ├── transfer.rs     # copie exclusive + BLAKE3 + vérification, déplacement sûr
            ├── report.rs       # rapport CSV
            └── mod.rs          # orchestration : scan → analyse (rayon) → doublons → plan → transfert
```
Le moteur est **100 % Rust, sans dépendance externe** (ni ExifTool ni FFmpeg) : `walkdir`, `infer`, `nom-exif`, `blake3`, `rayon`, `chrono`, `regex`, `serde`.

Garanties de sécurité : ouverture des destinations en création exclusive (`create_new`, jamais d'écrasement), noms uniques insensibles à la casse, vérification taille + hash après copie, suppression de la source (mode Déplacer) uniquement après copie vérifiée, destination exclue du scan si elle est dans la source, relance idempotente (les fichiers déjà présents sont reconnus par leur hash).

## Publier une release
Le workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) se déclenche sur un tag `v*` (ou manuellement) : tests + clippy sur Linux, puis `tauri-apps/tauri-action@v1` construit le `.dmg` universel macOS et les installateurs Windows `.exe` (NSIS) / `.msi`, et les publie dans la GitHub Release.

```bash
git tag v1.0.0
git push origin v1.0.0
```

## Licence
[MIT](LICENSE) © 2026 Matias
