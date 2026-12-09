# PicSorter — guide de travail

Application desktop (Tauri v2 + React/TypeScript + Rust) qui trie photos et vidéos
par vraie date de prise de vue, sans perte, sans mélange de dates et sans doublons.

## Architecture technique

### Backend Rust (`src-tauri/src/`)
| Module | Rôle |
|---|---|
| `lib.rs` | Point d'entrée Tauri, enregistrement des plugins et des commandes |
| `commands.rs` | Commandes Tauri : `start_sort`, `cancel_sort`, `open_path` |
| `engine/mod.rs` | Orchestration : scan → analyse (rayon) → doublons → plan → exécution → CSV |
| `engine/options.rs` | `SortOptions` (mode copie/déplacer, dry-run, arborescence, renommage, doublons, mini-icônes) |
| `engine/scan.rs` | Parcours `walkdir`, exclusion fichiers système, détection média (magic bytes `infer` + extensions) |
| `engine/dates.rs` | Cascade de dates : EXIF/conteneur (`nom-exif`) → sidecar JSON Takeout / XMP → nom de fichier/dossier |
| `engine/takeout.rs` | Résolution des sidecars Google Takeout (troncatures, `(1)`, `-modifié`/`-edited`) |
| `engine/dedup.rs` | Doublons exacts : groupement par taille puis hash `blake3` |
| `engine/plan.rs` | Calcul des destinations (arborescence, renommage, rafales `_1`, `_Sans_Date`, `_Doublons`, `_Miniatures_Ignorees`) |
| `engine/report.rs` | Rapport `rapport_tri.csv` |
| `engine/types.rs` | Types sérialisés vers le frontend (progression, entrées de journal, résumé) |

Événements émis vers le frontend : `sort://progress`, `sort://done`.

### Frontend React (`src/`)
| Fichier | Rôle |
|---|---|
| `App.tsx` | Mise en page, état global, écoute des événements |
| `i18n.ts` | Traductions FR / EN |
| `components/PresetBar.tsx` | Préréglages 1 clic |
| `components/FolderDrop.tsx` | Zone glisser-déposer + sélecteur natif |
| `components/OptionsPanel.tsx` | Options de classement |
| `components/Dashboard.tsx` | Progression, vitesse, ETA, 5 compteurs |
| `components/TreePreview.tsx` | Aperçu de l'arborescence générée |
| `components/LogView.tsx` | Journal filtrable |
| `lib/api.ts` | Pont typé vers les commandes Tauri (+ mock navigateur pour captures) |

## Règles d'or inviolables
1. **Git 100 % local** : jamais de `git push`, `git remote`, `gh`.
2. **Jamais la date système** (`mtime`/`ctime`) pour classer un média. Sans date fiable → `_Sans_Date/`.
3. **Aucune suppression silencieuse** : doublons → `_Doublons/` ou ignorés (laissés en place) ; erreurs → journal + `_Erreurs/`.
4. Mode **Copie** par défaut ; en mode Déplacer, la source n'est supprimée qu'après copie vérifiée (taille).
5. Ne jamais écraser un fichier existant à la destination (suffixe `_1`, `_2`…).
6. `/Users/matias/Downloads/Takeout` est intouchable.

## Checklist
- [x] **Étape 1 :** Initialisation Tauri v2 + React/TS/Tailwind + icônes `src-tauri/icons/`.
- [x] **Étape 2 :** Moteur de tri Rust complet + suite de tests unitaires `cargo test`.
- [x] **Étape 3 :** Interface utilisateur React complète (thèmes, langues, aperçu arborescence, logs filtrables).
- [x] **Étape 4 :** Validation bout-en-bout sur `/tmp/picsorter_test` + captures d'écran headless dans `docs/screenshots/`.
- [ ] **Étape 5 :** Workflow GitHub Actions `.github/workflows/release.yml` + `README.md` complet + vérification finale.
