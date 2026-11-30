# Nuvora — version Tauri (migration en cours)

Branche `tauri`. Plan complet : document « Nuvora — Analyse et plan de migration vers Tauri 2 ».
Le code Swift (`Nuvora/`, `project.yml`, `scripts/make-dmg.sh`) reste la référence jusqu'à la 0.2.0 ;
il sera retiré ensuite, comme pour Octopus (tag `swift-final`).

## Lancer

```
npm install
npm run tauri dev                 # développement, avec rechargement de la page
npm run build                     # vérification TypeScript + build de la page (dans dist-web/)
cargo test --workspace            # 35 tests portés du Swift + tests de compatibilité
cargo clippy --workspace --all-targets
npm run tauri build -- --debug    # app empaquetée de test : target/debug/bundle/macos/Nuvora.app
```

Prérequis : Node 20+, Rust (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`), outils en
ligne de commande d'Xcode (`xcode-select --install`).

Vérifier que le cœur relit tes vrais canvas sans rien perdre (lecture seule, rien n'est modifié) :

```
NUVORA_DATA_DIR="$HOME/Library/Application Support/Nuvora" cargo test -p nuvora-core -- --ignored --nocapture
```

> `tauri dev` lance un binaire hors de toute app : `src-tauri/Info.plist` n'est pas utilisé et les
> autorisations (micro, reconnaissance vocale) sont attribuées au Terminal. Pour les tester, compiler l'app.

## Organisation

| Dossier | Rôle |
| --- | --- |
| `crates/nuvora-core/` | Modèle et logique, portés de `Nuvora/Core` : aucun accès au disque, au réseau ni à macOS. Se teste seul, y compris sous Linux. Sera aussi compilé en WASM pour la page (étape 3). |
| `src-tauri/` | App Tauri : démarrage (`lib.rs`), commandes (`commands.rs`), emplacement des données (`paths.rs`) |
| `src/app/` | Coque de la page, état global (`store.ts`, zustand) |
| `src/lib/ipc.ts` | Tous les appels au Rust |
| `src/styles/tokens.css` | Variables (couleurs, typo, rayons) ; les couleurs ne s'écrivent qu'ici |
| `src/locales/en.json` | Traductions anglaises : clé = texte français |

Cargo est un espace de travail (`Cargo.toml` à la racine) : le dossier `target/` est à la racine.
La page est construite dans `dist-web/` (`dist/` reste celui des DMG et de l'appcast).

## Décisions (30/11/2026)

- **macOS seul** pour le moment.
- **Transcription** : moteur d'Apple, appelé depuis Rust avec `objc2` comme dans Octopus (repli : `swift-rs`).
- **Données** : pendant la migration, écriture dans `~/Library/Application Support/Nuvora-dev/` ;
  `Nuvora/` (version Swift) est seulement **lu**. À la 0.2.0 : retour à `Nuvora/`, sauvegarde horodatée
  au premier lancement. Voir `src-tauri/src/paths.rs`.
- **npm**, comme Octopus.
- **Réseau** : `/usr/bin/curl`, pas de client HTTP embarqué (aperçu des liens web, étape 6).
- **Mises à jour** (étape 8) : plugin `updater` de Tauri avec la clé partagée avec Flux et Octopus ;
  `appcast.xml` gardé pour que la 0.1.0 Swift se mette à jour vers la version Tauri.

## Règles

- **Format des fichiers** : celui de la version Swift, écrit par `nuvora_core::json` (clés triées, `\/`,
  identifiants en majuscules, dates à la seconde). Swift refuse les dates avec fraction de seconde :
  toujours passer par `Timestamp`. Ne jamais écrire un fichier avec `serde_json` directement.
- **Nouveau champ** dans un élément ou un lien : `#[serde(default)]` (et `skip_serializing_if` s'il est
  facultatif), sinon les anciens fichiers ne se lisent plus. Ajouter un cas dans `tests/compat_tests.rs`.
- **Un fichier illisible n'est jamais écrasé** (bibliothèque renommée, canvas non ouvert), comme en Swift.
- Commentaires en français, l'interface tutoie.
- Raccourcis clavier : lire `e.code`, pas `e.key` (en AZERTY, ⌘1 donne `e.key = "&"`).
- Sélecteur zustand : jamais un nouveau tableau ou objet à chaque appel (fenêtre noire).
- Nouvelle commande Tauri : l'ajouter à `generate_handler!` dans `src-tauri/src/lib.rs`, et à `src/lib/ipc.ts`.

## Avancement

| Étape | État |
| --- | --- |
| 0. Socle | Fait : Tauri 2, Vite, React, TypeScript, zustand, i18next, lucide-react ; lecture de la bibliothèque Swift |
| 1. Cœur Rust | Fait : `nuvora-core`, 35 tests portés, 5 tests de compatibilité + 1 test sur les vraies données |
| 2. Stockage et commandes | À faire |
| 3. Moteur du canvas | À faire |
| 4. Historique, sauvegarde, notes | À faire |
| 5. Bibliothèque et interface | À faire |
| 6. Médias et liens web | À faire |
| 7. Notes vocales | À faire |
| 8. Distribution | À faire |

## Écarts connus avec le Swift

- `FileClassifier` : listes d'extensions au lieu des `UTType` de macOS (`helpers::file_kind`).
- `Format.fileSize` n'est pas porté : la taille sera mise en forme dans la page (`Intl.NumberFormat`).
- Tri des noms (`localizedStandardCompare`) : imitation (sans casse ni accents, nombres par valeur),
  `library::standard_compare`.
