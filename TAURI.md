# Nuvora — version Tauri

App Tauri 2 + Rust + React + TypeScript : c'est l'app principale depuis la 0.2.0. Plan de la migration :
document « Nuvora — Analyse et plan de migration vers Tauri 2 ». L'ancienne app Swift (0.1.0) est dans `swift/`
et au tag `swift-final`, comme pour Flux.

## Lancer

```
npm install
npm run tauri dev                 # développement, avec rechargement de la page
npm run build                     # vérification TypeScript + build de la page (dans dist-web/)
npm test                          # tests de la page (vitest : géométrie du canvas)
cargo test --workspace            # tests du cœur et du stockage ; régénère aussi src/bindings/
cargo clippy --workspace --all-targets
npm run tauri build -- --debug    # app empaquetée de test : target/debug/bundle/macos/Nuvora.app
```

Prérequis : Node 20+, Rust (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`), outils en
ligne de commande d'Xcode (`xcode-select --install`).

Vérifier que le cœur relit tes vrais canvas sans rien perdre (lecture seule, rien n'est modifié) :

```
NUVORA_DATA_DIR="$HOME/Library/Application Support/Nuvora" cargo test -p nuvora-core -- --ignored --nocapture
```

> `tauri dev` lance un binaire hors de toute app : Tauri y intègre `src-tauri/Info.plist` (textes des
> autorisations), mais macOS attribue le micro et la reconnaissance vocale au Terminal. Pour les tester comme
> dans l'app publiée, compiler l'app.

## Organisation

| Dossier | Rôle |
| --- | --- |
| `crates/nuvora-core/` | Modèle et logique, portés de `Nuvora/Core` : aucun accès au disque, au réseau ni à macOS. Se teste seul, y compris sous Linux. `scene.rs` : ce que la page dessine (ordre d'affichage, liens visibles, conteneurs réduits). `edit.rs` : les modifications envoyées par la page (`CanvasEdit`). |
| `crates/nuvora-storage/` | Tout l'accès au disque (porté de `LibraryStore`, `SharedStore` et de l'enregistrement de `CanvasStore`) : bibliothèque, canvas, conteneurs partagés, import depuis la version Swift. `session.rs` : le canvas ouvert. `dev.rs` : canvas de test de 500 éléments. `settings.rs` : réglages (`settings.json`, reprise des préférences Swift). `fonts.rs` : polices installées. `files.rs` : app qui montre les fichiers. `media.rs` : fichiers importés dans un canvas (copie, taille des images, pages des PDF). `web.rs` : aperçu des liens web (page lue par `curl`, titre, image, icône). Pas de Tauri : se teste seul, sur des dossiers temporaires. |
| `src-tauri/` | App Tauri : démarrage (`lib.rs`), commandes (`commands.rs`, simples relais vers `nuvora-storage`), emplacement des données et copie du dossier Swift au premier lancement (`paths.rs`, `nuvora_storage::backup`), menus de macOS (`menu.rs`), transcription des notes vocales (`transcribe.rs`, framework Speech par `objc2-speech`, macOS seulement). `tauri.release.conf.json` : signature et archive de mise à jour, utilisé seulement par `scripts/release.sh` |
| `src/bindings/` | Types TypeScript **générés** depuis le Rust par `cargo test` (ts-rs). Ne pas les modifier à la main. |
| `src/app/` | Coque de la page, état global (`store.ts`, zustand), réglages (`settings.ts` : copie de `settings.json`, apparence, thème, polices, langue), mises à jour (`updater.ts` : branche `aervorn-ui`, qui fournit la logique, les textes et l'interface ; `saveBeforeRelaunch` enregistre le canvas ouvert avant la relance), menus de macOS (`menu.ts` : actions, sans doublon avec le clavier, testé par vitest) |
| `src/features/` | Une vue par partie de l'app (`sidebar`, `library`, `palette`, `migration`, `canvas`, `about`) |
| `src/features/library/` | Bibliothèque : icônes des canvas (`canvasIcons.tsx`, table symboles SF → lucide), choix de l'icône (`IconPicker`), calculs sur l'arbre des dossiers (`libraryTree.ts`, testé par vitest), glisser-déposer de la barre latérale (`libraryDrag.ts`) |
| `src/features/settings/` | Réglages (`SettingsScreen`, affichés à la place du canvas) |
| `src/features/palette/` | Palette ⌘K (`CommandPalette`) et recherche sans casse ni accents (`search.ts`, copie de `standard_contains`) |
| `src/features/canvas/voice/` | Notes vocales (7) : lecture (`playback.ts`, un seul `<audio>` à la fois), forme d'onde et transcription (`voiceActions.ts`), carte (`VoiceCard.tsx`), fenêtre d'enregistrement (`VoiceRecorder.tsx`) |
| `src/features/canvas/links/` | Liens web (6b) : actions (`linkActions.ts` : ajout, adresse, aperçu, ouvrir ; état des aperçus en cours et de la fenêtre), carte (`LinkCard.tsx`), fenêtre « Ajouter un lien » / « Modifier l'adresse » (`LinkAddressDialog.tsx`), adresses (`webAddress.ts`, copie de `WebAddress::parse`, testée par vitest) |
| `src/features/canvas/media/` | Fichiers du canvas (6a) : actions (`mediaActions.ts` : import, collage, aperçu, ouvrir, afficher, copier), cartes (`MediaCards.tsx`), aperçu en grand et « Renommer » (`MediaViewer.tsx`), dépôt depuis le Finder (`useFileDrop.ts`) |
| `src/features/canvas/` | Le canvas : `canvasStore.ts` (vue, sélection, geste en cours, modifications, enregistrement), `CanvasSurface` (calque monde, culling, grille), `ConnectionsLayer` (liens SVG), `ItemCard`, `SelectionLayer` (cadres, poignées, lien en cours), `Minimap`, `useCanvasInput` (molette, pincement, clavier), `useCanvasPointer` (clics et glisser), `geometry.ts` (copie de `geometry.rs`) et `sceneIndex.ts` (parents, conteneur visé, contraintes de taille, copiés de `ops.rs`), testés par vitest |
| `src/ui/` | Composants partagés (`ContextMenu`, `InlineRename`, `Keys`) |
| `src/features/canvas/export/` | Export PNG et PDF : zone et échelle (`exportPlan.ts`, testé), copie du canvas affichée le temps de la capture (`ExportStage`), puis `src-tauri/src/export.rs` (`createPDF` de WebKit, PNG par `sips`) |
| `src/features/canvas/tags/` | Étiquettes : actions et filtre (`tags.ts`), pastilles (`TagPills`), champ de l'inspecteur et « Nouvelle étiquette » (`TagEditor`), filtre de l'en-tête (`TagFilter`) |
| `swift/` | L'ancienne app Swift (0.1.0) : `Nuvora/`, `NuvoraTests/`, `project.yml`, `Support/`, `make-dmg.sh`. Plus compilée ni publiée ; référence pour les écarts |
| `scripts/release.sh` | Fabrique une version (voir « Publier ») |
| `src/lib/ipc.ts` | Tous les appels au Rust |
| `src/styles/tokens.css` | Variables (couleurs, typo, rayons) ; les couleurs ne s'écrivent qu'ici |
| `src/styles/canvas.css` | Styles du canvas (tailles des cartes en points du canvas) |
| `src/locales/en.json` | Traductions anglaises : clé = texte français |

Cargo est un espace de travail (`Cargo.toml` à la racine) : le dossier `target/` est à la racine.
La page est construite dans `dist-web/` (`dist/` reste celui des DMG, de `latest.json` et des notes de version).

## Décisions (30/11/2026)

- **macOS seul** pour le moment.
- **Transcription** : moteur d'Apple, appelé depuis Rust avec `objc2` comme dans Octopus (repli : `swift-rs`).
- **Données** : l'app publiée travaille dans `~/Library/Application Support/Nuvora/` (le dossier de la version
  Swift, même format). À son premier lancement, elle en fait une copie complète dans
  `Nuvora (sauvegardes)/Nuvora <date>`, avant toute lecture (témoin `.tauri-opened` dans `Nuvora/`) ; si la
  copie échoue, la bibliothèque n'est pas ouverte. `tauri dev` (build de debug) travaille dans `Nuvora-dev/` et
  ne fait que **lire** `Nuvora/` (bandeau d'import). Voir `src-tauri/src/paths.rs`.
- **npm**, comme Octopus.
- **Document du canvas ouvert dans Rust** (1/12/2026, remplace le WASM prévu par le plan) : le canvas ouvert est
  une session Rust (`CanvasSession`, dans l'état Tauri). La page reçoit une scène prête à dessiner
  (`CanvasScene`) et ne garde que la vue et l'état des gestes ; un geste s'anime dans la page et n'envoie
  l'opération à Rust qu'à la fin (étape 3b). Pas de logique du document écrite deux fois, pas de chaîne WASM.
  Seule la géométrie utile à chaque image (zoom, culling, courbes) est copiée en TypeScript (`geometry.ts`).
- **Réseau** : `/usr/bin/curl`, pas de client HTTP embarqué (aperçu des liens web, étape 6).
- **Mises à jour** (étape 8) : plugin `updater` de Tauri avec la clé partagée avec Flux et Octopus
  (`~/.tauri/flux-updater.key`, clé publique dans `tauri.conf.json`), `latest.json` dans la dernière release ;
  `appcast.xml` gardé pour que la 0.1.0 Swift se mette à jour vers la version Tauri (clé publique Sparkle dans
  `src-tauri/Info.plist`). Runtime durci désactivé (`hardenedRuntime: false`), comme Flux et Octopus : l'app
  n'est pas notarisée, et le micro n'a pas besoin d'autorisation de signature.

## Règles

- **Format des fichiers** : celui de la version Swift, écrit par `nuvora_core::json` (clés triées, `\/`,
  identifiants en majuscules, dates à la seconde). Swift refuse les dates avec fraction de seconde :
  toujours passer par `Timestamp`. Ne jamais écrire un fichier avec `serde_json` directement.
- **Nouveau champ** dans un élément ou un lien : `#[serde(default)]` (et `skip_serializing_if` s'il est
  facultatif), sinon les anciens fichiers ne se lisent plus. Ajouter un cas dans `tests/compat_tests.rs`.
- **Un fichier illisible n'est jamais écrasé** (canvas non ouvert, comme en Swift). `library.json` : copie mise de
  côté, puis bibliothèque reconstruite à partir des canvas du disque (`nuvora-storage/src/recover.rs`).
- Commentaires en français, l'interface tutoie.
- Raccourcis clavier : chiffres avec `e.code` (en AZERTY, ⌘1 donne `e.key = "&"`), lettres avec `e.key`
  (`e.code` est la position de la touche : en AZERTY, le A est à la place du Q du QWERTY).
- Sélecteur zustand : jamais un nouveau tableau ou objet à chaque appel (fenêtre noire).
- Nouvelle commande Tauri : l'ajouter à `generate_handler!` dans `src-tauri/src/lib.rs`, et à `src/lib/ipc.ts`.
- Nouveau type échangé avec la page : `#[cfg_attr(test, derive(ts_rs::TS))]` dans `nuvora-storage` (ou
  `#[cfg_attr(feature = "ts", derive(ts_rs::TS))]` dans `nuvora-core`), l'ajouter à la liste de
  `export_typescript_bindings` (`crates/nuvora-storage/src/lib.rs`), puis `cargo test` : `src/bindings/` est à jour.
- Toute écriture passe par `fsutil::write_atomic`, toute suppression par `fsutil::move_to_trash`,
  y compris le nettoyage des fichiers inutilisés d'`assets/` à l'ouverture d'un canvas.
- Le canvas ouvert s'enregistre depuis sa session : `canvas_save(id, viewport)` écrit le document de la
  session, et ne met à jour la bibliothèque (date, nombre de cartes) que si le contenu a changé. La page
  n'envoie jamais le document. Dupliquer un canvas ou préparer l'insertion d'un conteneur enregistre d'abord
  la session côté Rust (`flush_if_open`).
- Nouvelle modification du canvas : une variante de `CanvasEdit` (`edit.rs`), appliquée par
  `CanvasDocument::apply`, avec un test dans `tests/edit_tests.rs`. La page anime le geste (`gesture` dans
  `canvasStore.ts`) et n'envoie que le résultat, au relâchement (`canvas_edit`) ; elle garde l'aperçu jusqu'à
  l'arrivée de la nouvelle scène.
- Double-clic sur le canvas : reconnu dans `useCanvasPointer` à partir des appuis (500 ms, 6 points), et
  l'élément visé trouvé par la géométrie de la scène (`hitItem`). Ne pas utiliser l'événement `dblclick` :
  la capture du pointeur et WebKit l'adressent à la surface au lieu de la carte.
- Ce qui est cliquable dans une carte (case, lien, bouton, champ) porte `data-interactive` : un clic dessus
  ne sélectionne ni ne déplace la carte. Un champ qui défile lui-même porte `data-scrollable`.
- Historique : chaque `CanvasEdit` qui change le document fait une entrée (instantané complet, 100 au plus),
  sauf `is_silent()`. Un geste continu passe le même `group` à `canvas_edit` pour ne faire qu'une entrée ;
  `canvas_end_group` le termine. Annuler / rétablir : `canvas_undo` / `canvas_redo`. L'historique est
  celui du canvas ouvert (vidé quand on en ouvre un autre).
- Toute modification de `sceneIndex.ts` se reporte dans `ops.rs` / `model.rs` (et inversement).
- Format : les liens peuvent porter `fromSide` / `toSide` (côtés choisis à la main, étape 3c). Ce sont les
  seuls champs que la version Swift ne connaît pas : elle les ignore à la lecture et les perd si elle
  réenregistre le canvas (le lien redevient automatique, rien d'autre ne change).
- Avant d'ouvrir un autre canvas, la page enregistre la vue du canvas qu'elle quitte (`useCanvasStore.flush`).
- Toute modification de `geometry.ts` se reporte dans `geometry.rs` (et inversement) ; les tests comparent les mêmes cas.
- Glisser-déposer de la barre latérale : événements du pointeur (`pressToDrag`), pas le glisser-déposer HTML
  (Tauri le prend pour les fichiers déposés dans la fenêtre). Une zone de dépôt se déclare dans le DOM :
  `data-drop-folder="<id>"` (vide : la racine), `data-drop-none` pour couper une zone englobante, et la surface
  du canvas pour les conteneurs. Un clic qui suit un glisser est ignoré (`consumeDragClick`).
- Icône d'un canvas : le format de la version Swift ne change pas (symbole SF, `emoji:`, `file:`). Un nouveau
  symbole proposé s'ajoute à `SYMBOLS` (`canvasIcons.tsx`) avec son équivalent lucide ; un symbole inconnu
  s'affiche avec l'icône par défaut sans être réécrit. Les images d'`Icons/` arrivent par `library_icon`
  (octets bruts, adresse `blob:`), pas par le protocole `asset:`.
- Réglages : un nouveau réglage est un champ de `Settings` (`nuvora-storage/src/settings.rs`) avec sa valeur par
  défaut dans `Default` et `DEFAULT_SETTINGS` (`app/settings.ts`), lu avec `lenient` (une valeur illisible ne
  remet pas les autres à zéro) et, s'il existait en Swift, ajouté à la reprise de `from_swift_prefs`. La page lit
  avec `useSettings` et écrit avec `updateSettings` (le fichier entier part à Rust). Pas de stockage local.
- Couleurs claires et sombres : `light-dark(clair, sombre)` dans `tokens.css`, jamais de `prefers-color-scheme`
  (l'apparence forcée dans les réglages ne s'appliquerait pas).
- Fichiers d'un canvas : copiés dans `assets/` par Rust seulement (`media.rs`, `fsutil::copy_atomic` pour les
  gros fichiers), jamais écrits par la page. La page les lit avec `assetUrl` (`convertFileSrc`) : le protocole
  `asset:` n'est permis que dans le dossier des données et celui des miniatures (`lib.rs`, au démarrage). Un
  fichier sans chemin (collé) part en octets bruts (`canvas_import_data`, nom et position dans les en-têtes).
- Messages d'erreur : écrits en français dans Rust, traduits par la page (`src/app/errors.ts`, à utiliser à la place de
  `errorText` d'aervorn-ui). Un nouveau message s'ajoute à `en.json`, et à `ERROR_TEMPLATES` s'il a une partie
  variable. `errors.test.ts` vérifie que chaque texte de l'interface est traduit.
- Une modification silencieuse (transcription, aperçu, forme d'onde) est reportée dans l'historique
  (`History::apply_silent`) : annuler autre chose ne l'efface pas.
- Un seul conteneur par `sharedID` dans un canvas : la copie d'un conteneur synchronisé est indépendante.
- Raccourcis de l'app (⌘K, ⌘N, ⇧⌘N, ⌘,) : dans `App.tsx`, valables même pendant une saisie ; ceux du canvas restent
  dans `useCanvasInput`.

## Avancement

| Étape | État |
| --- | --- |
| 0. Socle | Fait : Tauri 2, Vite, React, TypeScript, zustand, i18next, lucide-react ; lecture de la bibliothèque Swift |
| 1. Cœur Rust | Fait : `nuvora-core`, 35 tests portés, 5 tests de compatibilité + 1 test sur les vraies données |
| 2. Stockage et commandes | Fait : `nuvora-storage` (13 tests), 23 commandes Tauri, types générés, barre latérale réelle, import depuis la version Swift |
| 3a. Canvas : affichage et navigation | Fait : session Rust + scène (5 tests), calque monde, zoom ancré (⌘ + molette, pincement), défilement, Espace + glisser, mode main (H / V), ⌘0 / ⌘1 / ⌘+ / ⌘−, grille adaptative, culling (+200 pt), cartes simples des 7 types, liens Bézier en SVG avec flèches et libellés, conteneurs réduits, miniature, vue enregistrée (600 ms, changement de canvas, fermeture, ⌘Q) |
| 3b. Canvas : édition spatiale | Fait : `CanvasEdit` (10 tests), clic, ⇧ / ⌘ clic, ⌘A, Échap, rectangle (conteneur pris seulement s'il est entier), déplacement avec aperçu et conteneur visé, rangement dans les conteneurs et croissance à l'arrivée, flèches (1 / 10 pt), redimensionnement 4 coins + 4 côtés (tailles minimales, proportions, conteneur réduit), poignées « + » et création de liens, clic sur un lien, Suppr, chevron des conteneurs |
| 3c. Liens aux côtés choisis | Fait : en tirant un lien, les 4 points d'accroche de la carte visée apparaissent ; lâché sur un point, le lien garde ce côté et celui du « + » de départ (`fromSide` / `toSide`, fixes quand on déplace les cartes) ; lâché sur la carte, il reste automatique. `CanvasEdit::SetConnectionSides` pour revenir à l'automatique (menu du lien à l'étape 5). 7 tests Rust, 3 vitest |
| 4a. Historique et enregistrement | Fait : historique dans la session Rust (`History`, 2 tests), ⌘Z / ⇧⌘Z, enregistrement en continu / toutes les N minutes / désactivé, ⌘S, voyant vert / orange / rouge dans l'en-tête, enregistrement à l'arrière-plan seulement si l'automatique est activé |
| 4b. Notes | Fait : rendu Markdown (blocs par Rust dans la scène, mise en forme dans la ligne par `markdown/inline.ts`, 3 tests), cases à cocher, compteur de tâches, saisie dans la carte (une entrée d'historique par saisie), barre Markdown (`markdown_apply`), éditeur complet flottant (code / aperçu, copier, supprimer), double-clic (fond : nouvelle note ; note, conteneur : saisie), note neuve laissée vide supprimée sans trace, titre des conteneurs, hauteur des notes à la mesure du texte (`FitNotes`, hors historique, 1 400 au plus). 3 tests Rust |
| 5a. Menus et outils du canvas | Fait : menus contextuels des éléments (couleur, relier, grouper, dupliquer, premier / arrière-plan, supprimer ; note : modifier, éditeur complet, copier ; conteneur : réduire, renommer, dégrouper, ne plus synchroniser) et des liens (sens, inverser, trait, couleur, libellé, ancrage automatique, supprimer), sous-menus ; barre flottante : nouvelle note, nouveau conteneur, type des liens ; ⌘D, ⌘G, ⇧⌘G, ⌘L, ⇧⌘] / ⇧⌘[, ⌥⌘1, ⌥⌘5 ; double-clic sur un lien (libellé) et dans le corps d'un conteneur (note) ; 10 nouvelles modifications Rust, 5 tests |
| 5b. Inspecteur | Fait : panneau « Détails » à droite (bouton dans l'en-tête, état gardé : `canvas.showInspector`) ; rien / plusieurs / un élément / un lien ; titre, date, modifier / renommer / ouvrir, dupliquer, copier le Markdown, couleur, tâches à cocher, contenu d'un conteneur (réduire, ne plus synchroniser), fichier, transcription, canvas où l'élément apparaît (clic : ouvrir), fils / parents / frères (clic : centrer et sélectionner), copier l'identifiant, supprimer ; lien : sens, trait, couleur, libellé, ancrage automatique. Bouton « Nouvelle note » (éditeur complet) dans l'en-tête. `canvas_inspect` (`nuvora_core::inspect`, 1 test) |
| 5c. Bibliothèque | Fait : glisser-déposer d'un canvas ou d'un dossier sur un dossier ou la racine (dossier fermé ouvert au survol, dépôt impossible refusé, Échap annule), menu « Déplacer vers », nombre de canvas et « + » sur les dossiers, nouveau sous-dossier ; icônes des canvas (symboles teintés, emoji, image personnelle copiée dans `Icons/`) et choix de l'icône et de la couleur ; palette ⌘K (commandes, canvas récents, recherche dans le nom et le contenu, conteneurs) ouverte aussi par le champ de recherche ; ⌘N, ⇧⌘N ; conteneurs : afficher (ouvre le canvas et cadre le conteneur), ajouter au canvas ouvert synchronisé ou en copie (menu, ou glisser sur le canvas, ⌥ : copie). `CanvasEdit::InsertContainer` et `container_insert` (2 tests), `canvas_import_icon` / `library_icon` (1 test), 6 vitest |
| 5d. Réglages et apparence | Fait : réglages à la place du canvas (⌘,, roue dentée en bas de la barre latérale, palette), panneaux Général, Canvas, Mises à jour ; apparence automatique / claire / sombre (fenêtre comprise), 7 thèmes de couleur, langue sans relancer, polices de l'interface et du canvas (liste lue par Rust), gestionnaire de fichiers (Finder, détecté, ou une app choisie : `reveal_path`), dossier des données ; enregistrement automatique, fond, magnétisme, miniature, sens des liens ; notes vocales et liens web (enregistrés pour les étapes 6 et 7). Barre latérale réductible en barre d'icônes, liste des conteneurs repliable gardée. `settings.json` (repris de la version Swift au premier lancement, gardé lors d'un import), 6 tests Rust |
| 6a. Fichiers | Fait : import (bouton trombone, ⌥⌘3), dépôt depuis le Finder là où on lâche, ⌘V (fichiers, image, texte), copie dans `assets/` par Rust (`media.rs` : taille en pixels avec l'orientation EXIF, pages d'un PDF, taille du fichier), cartes image, vidéo (image à 1 s, durée, bouton lire) et document (miniature Quick Look, extension, pages, taille), aperçu en grand (image, vidéo, PDF) ou Quick Look, ouvrir avec l'app par défaut, afficher dans le Finder (ou son remplaçant), enregistrer une copie, renommer ; menus et inspecteur. `CanvasEdit::AddFile`, `SetMedia`, `Rename`, 5 tests Rust, protocole `asset:` limité au dossier des données et aux miniatures |
| 6b. Liens web | Fait : ajout (bouton de la barre flottante, ⌥⌘4, adresse du presse-papiers proposée), ⌘V et dépôt d'une adresse (lien là où on lâche), carte (image de la page, icône du site, nom du site, titre, bouton ouvrir ; chargement), aperçu lu par Rust (`web.rs` : `curl`, `og:` / `twitter:` / `<title>`, icône, images réduites à 900 par `sips`, dans `assets/`) si le réglage le permet, double-clic : ouvrir ; menu (ouvrir, copier l'adresse, renommer, modifier l'adresse, actualiser l'aperçu) et inspecteur. `CanvasEdit::AddLink`, `SetAddress`, `SetLinkPreview` (hors historique), commandes `canvas_link_preview` et `clipboard_text`. 3 tests Rust (édition), 5 (lecture des pages), 2 vitest |
| 7. Notes vocales | Fait : enregistrement (bouton micro, ⌥⌘2 ; niveau du micro, durée, Annuler / Terminer, gardé si on ferme autrement, jeté sous 0,3 s ; micro refusé : message et bouton vers Réglages Système), carte (lire / pause, nom, durée puis avancement, forme d'onde cliquable pour lire à partir de là, transcription estompée en bas, erreur, bouton « Transcrire »), double-clic : lire, une seule lecture à la fois (arrêtée si la note disparaît ou si on change de canvas), forme d'onde et durée des fichiers audio importés, transcription sur le Mac (automatique si le réglage le veut, langue des réglages), menu (lire, transcrire / à nouveau, copier la transcription, créer une note avec) et inspecteur. `CanvasEdit::SetWaveform`, `SetTranscript` (hors historique), `media::import_recording`, commandes `canvas_add_recording`, `canvas_transcribe`, `canvas_asset_bytes`, `open_privacy_settings`. 1 test Rust |
| 8. Distribution | Fait : données dans `Nuvora/` avec copie au premier lancement (`backup.rs`, 2 tests) ; plugin `updater` + `process` (vérification au lancement si le réglage le veut, repris de `SUEnableAutomaticChecks` ; panneau « Mises à jour » des réglages ; ligne du pied de la barre latérale), menus de macOS complets comme en Swift (Nuvora, Fichier, Édition, Insertion, Canvas, Présentation, Fenêtre ; FR / EN ; 1 test Rust des raccourcis, 2 vitest), fenêtre « À propos », fenêtre rouverte à sa dernière taille et position (plugin `window-state`) ; `scripts/release.sh` (procédé d'Octopus), README (historique 0.2.0, compilation), code Swift dans `swift/` |

### Nouvelle apparence (décembre 2026, avant l'étape 8)

Direction inspirée de Toxvas : fonds chauds presque blancs ou presque noirs, bordures fines, petits libellés en
capitales, interface dense. Faite par zones, chacune essayée sur le Mac.

| Zone | État |
|---|---|
| 1. Couleurs et typographie | Fait : nouvelles variables dans `tokens.css` (fonds, trois niveaux de texte, tailles 10,5 / 11,5 / 13 / 15, pastille choisie, touches, étiquettes, ombres douces en deux couches) |
| 2. Barre latérale | Fait : « BIBLIOTHÈQUE », recherche avec ⌘ K dessinés (`ui/Keys.tsx`), sections « Sans dossier » / un dossier du premier niveau / Conteneurs (capitales, nombre, « ⋯ », « + »), ligne choisie en pastille claire, pied (Réglages ⌘,, Version, résumé « N canvas · N cartes ») |
| 3. En-tête et barres | Fait : nom, compteurs et « ● Enregistré » à gauche ; filtre par étiquette, annuler / rétablir, « Nouvelle note », bascule clair / sombre, détails à droite ; barre flottante et miniature blanches (gris foncé en sombre), outil actif en pastille grise |
| 4. Cartes, conteneurs, étiquettes | Fait : notes en 12 points avec une première ligne simple en titre gras, conteneurs (pastille de couleur, compteur, tirets plus marqués), liens plus fins, libellés en pastille ; étiquettes |
| 5. Inspecteur, réglages, fenêtres | Fait : panneau de détails sur le fond de la barre latérale, sections séparées par un filet, titres en capitales, boutons et lignes en surfaces blanches ; menus contextuels (survol à la couleur du thème, rose pour les actions dangereuses) et palette ⌘K (ligne choisie teintée de la couleur du thème) gardés ; fenêtres, éditeur complet, panneau du type de liens et barre Markdown en surfaces arrondies à ombre douce ; réglages en cartes neutres, la teinte ne colorant plus que l'icône du titre |

Étiquettes : sur toutes les cartes sauf les conteneurs (`CanvasItem.tags`, `CanvasEdit::SetTags`), une couleur par
étiquette pour toute la bibliothèque (`LibraryIndex.tags`, choisie d'après le nom par `tag_color`, modifiable),
ajoutées dans l'inspecteur (suggestions, Entrée, ⌫) et par le menu contextuel (« Étiquettes », plusieurs cartes à
la fois, « Nouvelle étiquette… ») ; filtre du canvas dans l'en-tête (les autres cartes s'estompent) ; trouvées par
la recherche ⌘K (avec ou sans `#`). La version Swift les ignore, et les perd si elle réenregistre un canvas.

## Tester la fluidité

En développement (`npm run tauri dev`), le bouton en forme de fiole dans la barre latérale crée un canvas
« Test 500 éléments » (50 conteneurs de 9 cartes, 220 liens, un conteneur sur sept réduit). Mesure faite
dans Chrome headless (pas WKWebView) : ~60 images/s en défilement et en zoom, 437 éléments dessinés au
cadrage complet, 32 à 100 %. À confirmer sur le Mac.

## Publier

1. Même version dans `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` et `package.json` ;
   `bundle.macOS.bundleVersion` augmenté de 1 (Sparkle le compare : la 0.1.0 Swift est le build 1) ; section
   « ### <version> » dans l'historique des deux README.
2. `./scripts/release.sh` : tests, app universelle signée « Aervorn Code Signing », DMG, `dist/latest.json`,
   `appcast.xml`. Il demande le mot de passe de la clé de mise à jour.
3. Puis, dans l'ordre affiché à la fin du script : commit et push du code, `gh release create` (DMG, archive de
   mise à jour, `latest.json`), puis commit et push d'`appcast.xml`.

À vérifier sur l'app publiée, la première fois : la copie de la bibliothèque Swift, le micro (protocole
`tauri:`), la transcription, la mise à jour depuis la 0.1.0 (Sparkle) puis entre deux versions Tauri.

## Tester sur tes vraies données

En développement, au premier lancement, `Nuvora-dev/` reçoit le canvas « Bienvenue ». Tant qu'il ne contient que lui, un bandeau
propose d'**importer** la bibliothèque Swift : copie de `Nuvora/` (jamais modifié) vers `Nuvora-dev/`.
Pour réimporter plus tard : mettre `~/Library/Application Support/Nuvora-dev` à la corbeille et relancer.

## Écarts connus avec le Swift

- `FileClassifier` : listes d'extensions au lieu des `UTType` de macOS (`helpers::file_kind`).
- `Format.fileSize` n'est pas porté : la taille est mise en forme dans la page (`fileSize` dans
  `Inspector.tsx`, `Intl.NumberFormat`, unités de 1 000 comme le Finder).
- Tri des noms (`localizedStandardCompare`) : imitation (sans casse ni accents, nombres par valeur),
  `library::standard_compare` ; dans la page, `Intl.Collator` avec `numeric`.
- Réglages (5d) : `settings.json` dans le dossier des données au lieu d'`UserDefaults`. Au premier lancement, ils
  sont repris des préférences de la version Swift (`~/Library/Preferences/io.github.aervorn.nuvora.plist`, lu sans
  être modifié) ; ceux que la version Tauri gardait dans le stockage local de la page (vue des détails, type des
  liens, enregistrement automatique, dernier canvas) ne sont pas repris.
- Langue : appliquée tout de suite, sans relancer Nuvora (en Swift : au prochain lancement, avec un bouton
  « Relancer »). Elle ne touche pas `AppleLanguages`.
- Thème de couleur : la teinte d'accentuation, comme en Swift ; « Couleur de macOS » prend `AccentColor` de WebKit.
- Polices : la liste vient des fichiers de polices de `/System/Library/Fonts` (et `Supplemental`),
  `/Library/Fonts` et `~/Library/Fonts`, lue par Rust (`fonts.rs`, table `name`). Les polices téléchargées à la
  demande par macOS (`AssetsV2`) n'y sont pas. Une police choisie absente du Mac reste choisie (WebKit prend
  alors celle de macOS). À vérifier sur le Mac : que WKWebView accepte les polices installées par l'utilisateur.
- Gestionnaire de fichiers « Automatique » : seulement le réglage global `NSFileViewer` (en Swift, aussi l'app qui
  ouvre les dossiers, que seul AppKit connaît). Afficher passe par `/usr/bin/open` (`-R`, `-a` ou `-b`), avec le
  Finder en secours.
- Panneau « Mises à jour » des réglages : seulement la version (plugin `updater` à l'étape 8).
- Icônes des canvas (5c) : les symboles SF sont dessinés avec l'icône lucide la plus proche (même nom enregistré,
  donc rien ne change pour la version Swift). « Tous les emoji… » n'ouvre pas la palette de caractères de macOS :
  ⌃⌘Espace dans le champ « Un autre emoji ». Formats d'image acceptés : PNG, JPEG, GIF, WebP, HEIC, SVG (en Swift,
  toute image).
- Palette ⌘K : pas encore « Rechercher les mises à jour… » (étape 8) ; en plus : « Nouveau conteneur »,
  « Choisir l'icône de ce canvas… », « Afficher le dossier des données ».
- Glisser un conteneur de la barre latérale sur le canvas pour l'y ajouter : nouveauté de la version Tauri (en
  Swift, menu contextuel seulement). Posé là où on le lâche, sans être rangé dans un conteneur, comme en Swift.
- Barre latérale : le numéro de version en bas ne lance pas encore la recherche de mises à jour (étape 8). Le
  bouton « Afficher le dossier des données » a rejoint les réglages (« Données ») et la palette.
- Recherche et liste des conteneurs : le canvas ouvert est relu depuis le disque (l'enregistrement continu le
  tient à jour), et non depuis la mémoire comme en Swift.
- Un canvas dont des conteneurs partagés ont reçu une nouvelle version est enregistré dès son ouverture
  (en Swift : 600 ms après).
- Double tape à deux doigts (« zoom intelligent ») : WKWebView ne le transmet pas à la page ; pas disponible.
- Liens aux côtés choisis à la main (3c) : nouveauté de la version Tauri ; « Ancrage automatique » dans le
  menu du lien les rend à Nuvora. Un lien replié sur un conteneur réduit retrouve des côtés calculés de ce
  côté-là.
- Menus : menus de la page (pas encore les menus natifs de macOS, étape 8), d'où les raccourcis gérés par
  la page.
- Flèches des liens : le trait s'arrête à la base de la flèche, orientée de ce point vers la pointe
  (`linkShape`). En Swift, le trait allait jusqu'à la pointe et la flèche suivait la tangente du bout de la
  courbe : sur une courbe qui tourne près de l'arrivée, le trait sortait par le côté de la tête.
- Le mode d'enregistrement automatique se choisit dans les réglages, et aussi dans le menu du voyant
  d'enregistrement (en-tête du canvas). À ⌘Q, Rust enregistre le canvas ouvert avec la dernière vue reçue.
- Saisie d'une note : envoyée à Rust 400 ms après la dernière frappe (en Swift, à chaque frappe), et tout de
  suite avec ⌘S, au changement de canvas, à la fermeture de la fenêtre et au passage à l'arrière-plan. Un
  ⌘Q en pleine saisie peut perdre ces 400 dernières millisecondes.
- Inspecteur (5b) : en plus de la version Swift, « Actualiser l'aperçu » d'un lien web (6b) et « Transcrire » d'une
  note vocale (7) ; les pastilles de couleur de la sélection dans l'en-tête
  restent dans le menu contextuel et l'inspecteur.
- Éditeur complet : pas de bouton « Dupliquer » (la duplication arrive avec les menus, étape 5) ni de
  bouton « nouvelle note dans l'éditeur complet » (barre d'outils, étape 5).
- Mise en forme dans une ligne : lecteur maison (`inline.ts`) à la place d'`AttributedString` ; gras,
  italique, code, barré, liens (ouverts dans le navigateur), caractères échappés.
- Notes vocales (7) : enregistrées par WebKit (micro du WebView, `MediaRecorder` en `audio/mp4`, AAC 128 kbit/s
  dans un `.m4a`) et non par `AVAudioRecorder` ; niveau du micro par Web Audio. Lues par `<audio>`. Forme d'onde :
  la page décode l'audio (`decodeAudioData`, à 8 000 Hz) et envoie 8 000 échantillons que Rust ramène à 64 barres
  (`waveform_bars`, comme en Swift) ; fichiers de plus de 300 Mo : pas de forme d'onde. Elle est aussi lue pour
  les notes qui n'en avaient pas (en Swift, seulement à l'ajout). Transcription : même réglage qu'en Swift
  (`SFSpeechRecognizer`, sur le Mac, ponctuation), en Rust par `objc2-speech` ; abandonnée après 30 minutes.
  Les textes d'autorisation (micro, reconnaissance vocale) sont dans `src-tauri/Info.plist`, que Tauri intègre
  aussi au binaire de `tauri dev`. À vérifier sur le Mac : l'autorisation du micro dans `tauri dev` (demandée au
  nom du Terminal ?) et dans l'app compilée (étape 8, protocole `tauri:`), et la transcription d'un
  enregistrement fait par WebKit.
- Aperçu des liens web (6b) : la page est téléchargée par `/usr/bin/curl` et Rust lit les balises de son en-tête
  (`og:title`, `twitter:title`, `<title>` ; `og:image`, `twitter:image` ; `apple-touch-icon`, l'icône déclarée la
  plus grande, sinon `/favicon.ico`). En Swift, LinkPresentation chargeait la page dans un WebKit invisible : les
  sites qui ne donnent leur titre qu'après leur JavaScript ont ici un aperçu plus pauvre (l'adresse à la place
  du titre). Images de plus de 900 pixels réduites par `sips`, en JPEG (PNG s'il l'était) ; en Swift, tout en
  PNG. Si le canvas est fermé avant la fin de la récupération, l'aperçu est perdu (« Actualiser l'aperçu »).
  Vérifié sur le Mac (01/12) : GitHub donne titre, image et icône (la toute première demande de son image peut
  échouer pendant que GitHub la fabrique : « Actualiser l'aperçu ») ; Reddit renvoie à `curl` une page sans
  image ni vrai titre (« Reddit »). Ce qui manque à un aperçu est écrit dans le terminal de `tauri dev`
  (lignes `[aperçu]`).
- Adresse proposée dans « Ajouter un lien web » : le presse-papiers est lu par Rust (`pbpaste`), pour éviter la
  bulle « Coller » de WebKit. « Modifier l'adresse » vérifie l'adresse pendant la saisie (en Swift : alerte
  après coup). Renommer un lien et lui laisser un nom vide rend le titre de la page.
- Aperçu rapide (6a) : images, vidéos et PDF s'affichent en grand dans la fenêtre (`MediaViewer`) ; les autres
  documents passent par Quick Look de macOS (`qlmanage -p`, dans une fenêtre à part). En Swift, tout passait
  par le panneau Quick Look de l'app.
- Miniatures (6a) : documents par Quick Look (`qlmanage -t`, gardées dans `~/Library/Caches/…/thumbnails`) ;
  images de plus de 2 400 pixels de côté aussi, et celles que WebKit ne lit pas (ICNS, PSD, photos RAW…), en
  petit comme en grand (les autres s'affichent telles quelles) ; vidéos : image à une
  seconde par WebKit (`#t=1`). L'icône d'un document vient de son extension (lucide), pas du Finder.
- Image collée (6a) : enregistrée dans son format, sans conversion en PNG (en Swift, ce qui n'était pas PNG,
  JPEG, GIF, HEIC ou WebP devenait du PNG ; WebKit affiche aussi le TIFF). La durée et la taille d'une vidéo sont
  lues par la page (`<video>`) et renvoyées à Rust hors historique (`SetMedia`).
- Dépôt (6a) : les fichiers du Finder arrivent par Tauri (`onDragDropEvent`). Sur macOS, sa position est déjà
  en points de la fenêtre (comme `clientX`), bien que Tauri la type en pixels physiques : ne pas la diviser par
  `devicePixelRatio`. Le texte glissé depuis une autre
  app par le glisser-déposer HTML. À vérifier sur le Mac : qu'une image glissée depuis Safari arrive bien
  (comme fichier ou comme adresse).
- ⌘V (6a) : WebKit n'envoie l'événement `paste` qu'à un champ modifiable ; quand le canvas a le clavier, ⌘V
  donne le clavier une fraction de seconde à un champ invisible (`paste-catcher`), qui reçoit le collage.
- ⌘Z / ⇧⌘Z sont des raccourcis de la page tant que les menus natifs n'existent pas (étape 8) ; dans un
  champ de texte, ils restent ceux du champ.
- Le type des prochains liens se choisit dans la barre flottante ; le sens aussi dans les réglages (même réglage).
- Pendant un déplacement ou un redimensionnement, les conteneurs ne s'agrandissent qu'au relâchement (en
  Swift, en direct). Les cartes déplacées passent au-dessus des autres le temps du geste.
