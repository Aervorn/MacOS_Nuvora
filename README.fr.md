<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="Design/Nuvora-icon-dark.svg" />
    <img src="Design/Nuvora-icon.svg" width="128" alt="Icône de Nuvora" />
  </picture>
</p>

<h1 align="center">Nuvora</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Nuvora/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Nuvora?label=version&color=6C4DF6" alt="Dernière version" /></a>
  <img src="https://img.shields.io/badge/macOS-26%2B-1E1748?logo=apple&logoColor=white" alt="macOS 26+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universelle-12A8C2" alt="App universelle" />
  <img src="https://img.shields.io/badge/100%25-local-FFC85C" alt="100 % local" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-2DD4BF" alt="Licence MIT" /></a>
</p>

<p align="center">
  <a href="README.md">🇬🇧 English</a> · 🇫🇷 Français
</p>

---

Nuvora te donne des **canvas infinis** sur macOS pour poser tes idées : notes texte, texte libre, émojis, notes vocales, images, vidéos, documents et liens web, reliés par des flèches et rangés dans des conteneurs que tu peux réduire.

C'est **100 % local** : pas de compte, pas de cloud, pas de télémétrie. Tes canvas vivent dans un dossier de ton Mac, rangés en dossiers, dans une interface native en mode clair ou sombre avec plusieurs thèmes de couleur, en français ou en anglais.

> [!NOTE]
> **Fait avec l'aide de l'IA.** Nuvora est un projet personnel, construit avec [Claude](https://claude.ai), l'assistant IA d'Anthropic : mes compétences seules n'auraient pas suffi à le coder entièrement moi-même. J'ai décidé de ce que l'app devait faire, fait les choix de conception et testé chaque version ; Claude a écrit une grande partie du code. Autant le dire franchement.

## 📸 Captures d'écran

<p align="center">
  <img src="docs/screenshots/canvas-fr.jpg" width="800" alt="Un canvas avec un conteneur, des liens et le panneau de détails" />
</p>

<p align="center">
  <img src="docs/screenshots/notes-fr.jpg" width="800" alt="L'éditeur complet d'une note en Markdown" />
</p>

<p align="center">
  <img src="docs/screenshots/tags-fr.jpg" width="800" alt="Des étiquettes sur les cartes, avec le canvas filtré par une étiquette" />
</p>

<p align="center">
  <img src="docs/screenshots/links-fr.jpg" width="800" alt="Le choix du type des prochains liens" />
</p>

<p align="center">
  <img src="docs/screenshots/palette-fr.jpg" width="800" alt="La palette de recherche ⌘K" />
</p>

<p align="center">
  <img src="docs/screenshots/icons-fr.jpg" width="800" alt="Le choix de l'icône d'un canvas" />
</p>

## ✨ Fonctionnalités

### ♾️ Canvas infini

- Déplace-toi avec deux doigts (ou la molette), zoome en pinçant ou avec **⌘ + molette**, maintiens **Espace** et glisse pour faire défiler. Un double tapotement à deux doigts affiche tout.
- **⌘1** affiche tout (ou la sélection), **⌘0** revient à 100 %, **⌘+ / ⌘−** zooment.
- Sélectionne d'un clic, avec **⇧** pour ajouter, ou en traçant un rectangle sur le fond. Déplace à la souris ou aux flèches (**⇧** pour aller plus vite), redimensionne par n'importe quel côté ou coin.
- Une **barre flottante** en bas ajoute tous les types d'éléments et règle le type des liens ; une **miniature** en bas à droite montre tout le canvas et déplace la vue quand tu cliques ou glisses dedans.
- L'en-tête indique le nombre de cartes et de conteneurs, si le canvas est enregistré, et propose les couleurs pour la sélection.
- Le **mode main** (H) fait défiler en glissant n'importe où, pratique à la souris ; V revient à la sélection.
- Un **panneau de détails** à droite montre l'élément sélectionné : ses actions, ses tâches, les canvas où il apparaît, et ses **fils** (flèches qui en partent), **parents** (flèches qui y arrivent) et **frères** (liens sans flèche). Un clic centre la vue sur l'un d'eux.
- **Repères d'alignement** : pendant que tu déplaces ou redimensionnes un élément, il se cale sur les bords et les centres de ses voisins, et sur des espacements égaux, avec des lignes de repère. Maintiens **⌘** pour le placer librement. Ou choisis le fond à points ou quadrillé et l'alignement sur la grille.
- Annuler et rétablir sur tout (**⌘Z / ⇧⌘Z**).

### 🔗 Liens entre éléments

- Survole un élément et tire l'un des petits points de ses quatre côtés vers un autre : le lien suit les éléments quand ils bougent.
- Chaque lien a un **sens** (aucun, →, ←, ↔), un trait plein, en tirets ou en pointillés, une couleur et un **libellé** facultatif (double-clic sur le lien). Le type des prochains liens se choisit dans la barre flottante ; sélectionne un lien pour le modifier au même endroit. Un canvas peut mélanger tous les types.
- **⌘L** relie les deux éléments sélectionnés.

### 📦 Conteneurs

- **⌘G** groupe la sélection dans un conteneur ; un élément déposé dans un conteneur lui appartient et bouge avec lui. Les conteneurs peuvent s'imbriquer.
- Un conteneur peut être **partagé entre plusieurs canvas** : clic droit dessus dans la liste Conteneurs de la barre latérale, puis ajoute-le au canvas ouvert, soit synchronisé (une modification faite dans un canvas se retrouve dans les autres à leur prochaine ouverture), soit en copie indépendante.
- Le chevron **réduit** un conteneur : son contenu est masqué, l'en-tête indique combien d'éléments il contient et de quels types, et les liens vers les éléments masqués pointent vers le conteneur.
- **⇧⌘G** dégroupe (le contenu reste).

### 🏷️ Étiquettes

Ajoute une ou plusieurs **étiquettes** à n'importe quelle carte, depuis le panneau de détails ou le menu contextuel, sur plusieurs cartes à la fois. Chaque étiquette a sa couleur, choisie automatiquement et modifiable. Un filtre estompe les cartes qui n'ont pas l'étiquette choisie, et **⌘K** retrouve les cartes par étiquette.

### 📝 Notes texte

Double-clique sur le fond pour écrire. Les notes s'écrivent en **Markdown** : titres, listes, citations, blocs de code, `**gras**`, `*italique*`, `` `code` ``, `[liens](https://…)`, et des **tâches** (`- [ ] à faire`) à cocher directement sur le canvas, avec leur avancement affiché sur la note. Les notes s'agrandissent pour montrer tout leur texte. Une **barre de mise en forme** apparaît pendant la modification (gras, italique, code, titre, listes, tâches, citation, lien), et un **éditeur complet** (flottant, déplaçable) propose le code Markdown et un aperçu rendu. Neuf couleurs.

### ✏️ Texte libre et émojis

- **Texte libre** (**⌥⌘6**) : du Markdown écrit directement sur le canvas, sans carte autour. Quatre tailles, de petit à très grand ; tu règles sa largeur, sa hauteur suit le texte. Sa couleur teinte les caractères.
- **Émojis** (**⌥⌘7**) : choisis-en un dans le sélecteur intégré (recherche par nom ou mot-clé, récents, catégories) et pose-le sur le canvas, sans carte. Il se redimensionne par les coins ; double-clique dessus pour le remplacer.
- Les deux se comportent comme des cartes : liens, étiquettes, conteneurs.

### 🖍️ Surligneur

**⌥⌘8** pose une bande de couleur transparente qu'on déplace, redimensionne et recolore, par-dessus n'importe quoi sur le canvas. Les clics la traversent : on l'attrape par son bord. Elle n'a pas de lien et ne suit pas ce qu'elle couvre ; sélectionne les deux pour les déplacer ensemble.

### 📤 Export en PNG ou PDF

Exporte tout le canvas, ou seulement la sélection, en **image PNG** ou en **PDF d'une page** à la taille du contenu, sur fond uni (bouton de l'en-tête, menu Fichier, menu contextuel ou **⌘K**). Les très grands canvas sont réduits.

### 🎙️ Notes vocales

- Enregistre directement dans Nuvora (**⌥⌘2**) : niveau du micro en direct, puis la note apparaît sur le canvas.
- Aperçu du contenu : **forme d'onde** où cliquer pour aller à un moment, durée, et **transcription** faite **sur ton Mac** par la reconnaissance vocale de macOS (rien n'est envoyé en ligne). Les fichiers audio importés deviennent aussi des notes vocales.
- Une note texte à partir d'une transcription, en un clic.

### 🖼️ Images et vidéos

Dépose-les depuis le Finder, colle-les (**⌘V**) ou ajoute-les avec **⌥⌘3**. Donne-leur un **nom** (clic droit › Renommer…) pour t'y retrouver : il s'affiche sur l'image et la recherche le trouve. Les images gardent leurs proportions ; les vidéos montrent une image et leur durée, et se lisent dans Aperçu rapide.

### 📄 Documents

PDF, Word, Excel, PowerPoint, Keynote, Pages, texte… avec un **aperçu de leur première page** (Quick Look), le type de fichier, le nombre de pages (PDF) et la taille. Double-clic pour Aperçu rapide, ou ouverture dans leur app.

### 🌐 Liens web

Colle une adresse ou utilise **⌥⌘4** : Nuvora affiche une carte avec le **titre, l'image et l'icône du site**, lus une seule fois sur le site lui-même et gardés avec le canvas. Désactivable dans les réglages si tu préfères qu'aucune page ne soit jamais chargée.

### 🗂️ Canvas et dossiers

Autant de canvas que tu veux, rangés en **dossiers et sous-dossiers** dans la barre latérale. Glisse un canvas ou un dossier sur un dossier pour l'y ranger, duplique, renomme. Chaque canvas peut avoir son **icône** : un symbole teinté, n'importe quel emoji, ou une image à toi. **⌘K** ouvre une palette qui trouve les canvas par leur nom et par leur contenu (notes, transcriptions, noms de fichiers, liens, libellés des liens) et lance les commandes. Une liste **Conteneurs** rassemble les conteneurs de tous les canvas : un clic y conduit. La barre latérale se réduit à une barre d'icônes. Les canvas supprimés vont à la corbeille de macOS.

### 📥 Capture rapide et boîte de réception

- Depuis **n'importe quelle app**, **⌃⌥⌘N** ouvre une petite fenêtre pour noter une idée (en Markdown, ou une adresse web), et **⌃⌥⌘S** enregistre l'onglet affiché dans ton navigateur (Safari, Chrome, Vivaldi, Arc, Brave, Edge, Opera, Firefox, Zen…). Les deux raccourcis se changent dans les **Réglages**.
- Tout arrive dans le canvas **Boîte de réception**, épinglé en haut de la barre latérale (affiché même vide, si tu veux).
- Clic droit › **Envoyer vers** déplace des cartes dans un autre canvas (**Copier vers** les copie), avec leur contenu, les liens entre elles et leurs fichiers.

### 🕒 Chronologie

**⌘Y** (ou **Chronologie** en haut de la barre latérale) montre toutes les cartes de la bibliothèque par jour de création, en miniatures ou en liste avec un aperçu complet : texte, images, PDF, vidéos, notes vocales. Filtre par canvas, période et étiquette ; un clic ouvre la carte dans son canvas.

### 🤖 Apps IA (MCP)

Active **Réglages › Connexion aux apps IA** : pendant que Nuvora est ouvert, Claude Desktop, Claude Code ou une autre app compatible MCP peut chercher, lire, créer, modifier et supprimer des cartes, les relier et dessiner des diagrammes. Seulement depuis ton Mac, avec un jeton que tu contrôles ; ce qui touche le canvas ouvert s'annule avec **⌘Z**. Les réglages donnent la commande pour Claude Code et la configuration pour Claude Desktop.

### 📤 Export et import Markdown

**Fichier › Exporter en Markdown…** écrit un canvas dans un dossier lisible dans Obsidian : un fichier `.md` par carte (avec ses étiquettes), ses fichiers, une vue d'ensemble et sa disposition complète. **Importer un dossier Markdown…** le remet tel qu'il était, avec ce qui a été modifié ailleurs, ou transforme n'importe quel dossier de notes Markdown en canvas.

### 💾 Enregistrement

Les canvas sont enregistrés en continu par défaut. Dans les **Réglages**, tu peux enregistrer toutes les 1 à 30 minutes, ou désactiver l'enregistrement automatique et enregistrer avec **⌘S**. Dans tous les cas, le canvas est enregistré quand tu en changes et quand tu quittes.

### 🎨 Apparence

Apparence claire, sombre ou celle de macOS (l'icône du Dock la suit), plusieurs **thèmes de couleur**, et le choix des **polices** de l'interface et du canvas. Les réglages s'ouvrent avec **⌘,** dans la fenêtre. Les fichiers s'affichent dans le Finder ou dans l'app qui le remplace sur ton Mac (détectée automatiquement, ou choisie dans les réglages).

## 🧩 Compatibilité

**macOS 26 (Tahoe) ou plus récent**, sur Mac Apple Silicon et Intel. Interface en français et en anglais (suit macOS, ou se choisit dans les réglages).

## ⌨️ Raccourcis clavier

| Action | Raccourci |
|---|---|
| Nouveau canvas / nouveau dossier | ⌘N / ⇧⌘N |
| Note · note vocale · fichier · lien · conteneur | ⌥⌘1 · ⌥⌘2 · ⌥⌘3 · ⌥⌘4 · ⌥⌘5 |
| Texte libre · émoji · surligneur | ⌥⌘6 · ⌥⌘7 · ⌥⌘8 |
| Capture rapide : idée · onglet du navigateur (depuis n'importe quelle app, modifiables) | ⌃⌥⌘N · ⌃⌥⌘S |
| Chronologie | ⌘Y |
| Coller sur le canvas (fichiers, image, adresse, texte) | ⌘V |
| Dupliquer · grouper · dégrouper · relier deux éléments | ⌘D · ⌘G · ⇧⌘G · ⌘L |
| Premier plan · arrière-plan | ⇧⌘] · ⇧⌘[ |
| Tout afficher · taille réelle · zoom avant · zoom arrière | ⌘1 · ⌘0 · ⌘+ · ⌘− |
| Modifier l'élément sélectionné / terminer | ↩ / Échap ou ⌘↩ |
| Enregistrer | ⌘S |
| Supprimer | ⌫ |
| Recherche et commandes | ⌘K |
| Mode main · mode sélection | H · V |
| Se déplacer sur le canvas | Espace maintenu + glisser |
| Réglages | ⌘, |

## 🔐 Autorisations

| Autorisation | Pourquoi | Quand |
|---|---|---|
| **Micro** | Enregistrer les notes vocales. | Au premier enregistrement. |
| **Reconnaissance vocale** | Transcrire les notes vocales, sur ton Mac. | À la première transcription (désactivable dans les Réglages). |
| **Automatisation** | Lire l'onglet du navigateur enregistré avec ⌃⌥⌘S (Safari, Chrome, Vivaldi, Arc, Brave, Edge). | La première fois pour chaque navigateur. |
| **Accessibilité** | Lire la barre d'adresse des navigateurs qui ne se pilotent pas (Opera, Firefox, Zen). | Au premier onglet enregistré depuis l'un d'eux. |

Si une langue de transcription n'est pas encore disponible sur ton Mac, télécharge-la en activant la dictée dans **Réglages Système › Clavier**.

## 🔒 Confidentialité

Nuvora ne collecte rien et n'envoie rien te concernant : pas de compte, pas de statistiques, pas de pistage. Tes canvas et leurs fichiers restent sur ton Mac, dans `~/Library/Application Support/Nuvora/` (Time Machine les sauvegarde avec le reste). Les fichiers importés sont copiés dans le canvas, qui reste complet même si l'original bouge.

Les seules requêtes réseau sont :

- l'aperçu d'un lien web que tu ajoutes (titre, image et icône lus sur ce site, une seule fois ; désactivable) ;
- les mises à jour (ce dépôt GitHub).

Le serveur MCP pour les apps IA est désactivé par défaut ; une fois activé, il n'écoute que sur ton Mac (`127.0.0.1`) et demande un jeton.

Les transcriptions se font sur ton Mac : l'audio n'en sort jamais.

## 📥 Installation

1. Télécharge `Nuvora-x.y.z.dmg` depuis la [dernière version](https://github.com/Aervorn/MacOS_Nuvora/releases/latest).
2. Ouvre-le et glisse **Nuvora** sur le dossier **Applications**.
3. Lance Nuvora depuis ton dossier Applications.

> [!WARNING]
> **Nuvora n'est pas notarisé par Apple.** Il est signé avec le certificat de son auteur, pas avec un compte développeur Apple payant : macOS le bloque donc à la première ouverture. C'est normal, et il suffit de l'autoriser une fois :
>
> 1. Ouvre Nuvora : macOS indique qu'il ne peut pas le vérifier. Clique sur **Terminé**.
> 2. Ouvre **Réglages Système › Confidentialité et sécurité** et descends jusqu'à la section **Sécurité**.
> 3. À côté du message concernant Nuvora, clique sur **Ouvrir quand même**, puis confirme avec ton mot de passe.
>
> Si tu préfères le Terminal : `xattr -dr com.apple.quarantine /Applications/Nuvora.app`
>
> Tu peux vérifier que le téléchargement est authentique en comparant son empreinte SHA-256 (`shasum -a 256 Nuvora-x.y.z.dmg`) avec celle indiquée dans les notes de version.

## 🔄 Mises à jour

Nuvora cherche une nouvelle version à chaque lancement, puis toutes les 24 heures. Aucune fenêtre ne s'ouvre toute seule : la ligne **Mises à jour**, en bas de la barre latérale, affiche un point et le numéro de la nouvelle version. Clique dessus pour lire les nouveautés, puis sur **Installer et relancer**. La ligne montre ensuite l'avancement du téléchargement.

Pour chercher toi-même, clique sur cette ligne, passe par le menu Nuvora › **Rechercher les mises à jour…**, ou par **Rechercher maintenant** dans Réglages › Mises à jour, où tu peux aussi couper la recherche automatique.

Avant de se relancer, Nuvora termine et enregistre ce que tu es en train d'écrire ou d'enregistrer. S'il n'y arrive pas (disque plein…), il ne se relance pas et te dit pourquoi ; clique ensuite sur **Relancer Nuvora** pour réessayer, sans rien retélécharger. Tes canvas et tes réglages sont conservés.

> [!NOTE]
> Rien ne s'installe sans ton accord. Les mises à jour sont signées, et Nuvora refuse tout fichier qui n'a pas été signé par l'auteur.

> [!NOTE]
> **Tu viens de la 0.1.0 ?** La version 0.2.0 est une reconstruction de Nuvora (Tauri, Rust et React à la place de Swift). La 0.1.0 la propose comme une mise à jour ordinaire. Elle garde tes canvas et tes réglages, et fait une copie complète de ta bibliothèque à son premier lancement, dans `~/Library/Application Support/Nuvora (sauvegardes)/`.

## 📝 Historique des versions

### 0.5.4
- **Mises à jour** : Nuvora cherche maintenant une nouvelle version à chaque lancement, puis toutes les 24 heures, même après une veille du Mac. Ton ancien choix pour la recherche automatique est gardé.
- **Mises à jour** : l'avancement du téléchargement s'affiche dans la ligne de la barre latérale. Barre réduite, un point sur l'icône des Réglages signale une mise à jour.
- **Mises à jour** : si ton canvas n'a pas pu être enregistré avant la relance, clique sur **Relancer Nuvora** pour réessayer, sans rien retélécharger. Une note vocale qui n'a pas pu être enregistrée est gardée et réessayée.
- Correction : après une mise à jour, Nuvora revient au premier plan (à partir de la prochaine mise à jour).
- **Sécurité de tes données** : si la liste de tes canvas devient illisible, Nuvora la reconstruit à partir des canvas présents sur ton Mac, garde l'ancien fichier et te prévient.
- **Sécurité de tes données** : les images et fichiers qu'un canvas n'utilise plus vont à la corbeille, au lieu d'être supprimés définitivement.

### 0.5.3
- Amélioration : les deux colonnes des **Réglages** ont maintenant une hauteur proche, même quand la connexion aux apps IA est activée.
- Amélioration : dans **Connexion aux apps IA**, choisis **Claude Code** ou **Claude Desktop** pour n'afficher que ce qu'il faut copier.

### 0.5.2
- Nouveau : une mise à jour s'ouvre dans une **fenêtre**, avec ses nouveautés, comme dans mes autres apps. Clique sur « Mise à jour » en bas de la barre latérale, ou passe par **Nuvora › Rechercher les mises à jour…** : tu n'es plus envoyé dans les Réglages.
- Nouveau : la progression du téléchargement s'affiche dans cette fenêtre, que tu peux fermer sans l'interrompre.
- Amélioration : avant de se relancer, Nuvora termine et enregistre ce que tu es en train d'écrire ou d'enregistrer. S'il n'y arrive pas (disque plein…), il ne se relance pas et te dit pourquoi.
- Correction : une recherche ratée depuis la barre latérale affiche maintenant la raison.
- À savoir : la mise à jour vers cette version passe encore par les Réglages ; la fenêtre apparaîtra à la suivante.

### 0.5.1
- Nouveau : dans les Réglages, l'**Apparence** et la **Langue** se choisissent d'un clic. Le premier choix s'appelle **Système** dans les deux : il suit macOS (français, sinon anglais pour la langue).
- Correction importante : dupliquer un **conteneur synchronisé** pouvait vider l'original à la réouverture du canvas. La copie est maintenant indépendante.
- Correction : après un enregistrement raté (disque plein…), **⌘S** réessaie vraiment, et changer de canvas ne fait plus perdre les modifications.
- Correction : une **note vocale** en cours d'enregistrement est gardée si tu changes de canvas, et l'enregistrement ne repart plus tout seul en revenant des Réglages. Échap et ↩ marchent sans cliquer dans la fenêtre.
- Correction : annuler une modification avec ⌘Z ne fait plus disparaître une transcription ou un aperçu de lien arrivé entre-temps, et recliquer sur le canvas ouvert ne vide plus l'historique.
- Correction : fermer la fenêtre quitte Nuvora même après une **capture rapide** ; la fenêtre de capture suit la langue et le thème choisis, et garde une idée commencée si tu cliques ailleurs.
- Correction : **Nouveau jeton** (connexion aux apps IA) ne laisse plus le serveur arrêté sur une erreur de port.
- Correction : la **Chronologie** montre le texte des notes vocales et se met à jour après une capture ; l'import Markdown garde les étiquettes modifiées dans Obsidian.
- Correction : les commandes de ⌘K et des menus n'agissent plus sur un canvas caché par les Réglages ou la Chronologie.
- Amélioration : les messages d'erreur, les heures et les nombres s'affichent dans la langue de l'app, et la **boîte de réception** prend son nom dans cette langue (sauf si tu l'as renommée).
- Limite : certaines erreurs gardent un détail technique en anglais, fourni par macOS.

### 0.5.0
- Un **look commun** avec mes autres apps (Navloom, Flux, Glypho, Vestora) : mêmes boutons, fenêtres, boîte À propos, menus et couleurs, avec des rayons de coins et des tailles de texte cohérents.
- Les **notes de version** s'affichent maintenant dans la langue de l'app, avec le même format que les autres apps.
- Le fond des fenêtres est un peu plus sombre et les cartes du canvas ont des coins plus arrondis.

### 0.4.1
- La **boîte de réception** n'est plus comptée comme un canvas dans le total de la bibliothèque (bas de la barre latérale) et dans la palette ⌘K ; ses cartes le restent.

### 0.4.0
- **Surligneur** (⌥⌘8) : une bande de couleur transparente à déplacer, redimensionner et recolorer par-dessus n'importe quoi sur le canvas ; les clics la traversent, on l'attrape par son bord.
- **Export en PNG ou PDF** : tout le canvas ou seulement la sélection, depuis le bouton de l'en-tête, le menu Fichier, le menu contextuel ou ⌘K.

### 0.3.0
- **Texte libre et émojis** posés directement sur le canvas, sans carte (⌥⌘6, ⌥⌘7), avec un sélecteur d'émojis intégré.
- **Capture rapide** depuis n'importe quelle app : une idée (⌃⌥⌘N) ou l'onglet du navigateur (⌃⌥⌘S), dans une nouvelle **boîte de réception** épinglée en haut de la barre latérale ; raccourcis modifiables. Clic droit › **Envoyer vers / Copier vers** un autre canvas.
- **Chronologie** (⌘Y) : toutes les cartes de la bibliothèque par jour, en miniatures ou en liste avec un aperçu complet, filtrées par canvas, période et étiquette.
- **Serveur MCP** : Claude Desktop, Claude Code et d'autres apps IA peuvent chercher, lire, créer, modifier et relier des cartes, et dessiner des diagrammes.
- **Export et import Markdown** d'un canvas, en dossier lisible dans Obsidian.
- **Repères d'alignement** pendant les déplacements et redimensionnements ; l'icône du Dock suit le mode clair ou sombre ; on peut désormais tirer un lien depuis une carte sélectionnée.

### 0.2.0
- Nuvora est reconstruit avec Tauri, Rust et React : mêmes fonctions, mêmes fichiers. Tes canvas et tes réglages sont conservés, et une copie complète de ta bibliothèque est faite au premier lancement.
- Nouvelle apparence : une interface plus légère et plus dense, avec des sections dans la barre latérale, un en-tête qui montre l'état de l'enregistrement avec annuler, rétablir et la bascule clair / sombre, et des cartes, conteneurs et liens redessinés.
- **Étiquettes** sur les cartes : une couleur par étiquette, ajoutées depuis le panneau de détails ou le menu contextuel (plusieurs cartes à la fois), un filtre qui estompe les autres cartes, et la recherche ⌘K les trouve.
- Aperçus des liens web lus directement sur le site ; notes vocales enregistrées et lues dans l'app, toujours transcrites sur ton Mac.
- Les mises à jour passent désormais par le module de Tauri : c'est la dernière version livrée par Sparkle.

### 0.1.0
- Première version : canvas infinis rangés en dossiers, notes texte, notes vocales avec forme d'onde et transcription sur le Mac, images, vidéos, documents avec aperçu, liens web avec aperçu.
- Liens avec sens, style, couleur et libellé ; conteneurs imbriquables et réductibles.
- Notes en Markdown avec tâches, panneau de détails, mode main, thèmes de couleur, icônes des canvas, palette ⌘K, liste des conteneurs.
- Barre flottante, miniature, recherche par nom et par contenu, enregistrement en continu ou toutes les quelques minutes.
- Glisser-déposer et coller depuis le Finder et les autres apps, annuler et rétablir, grille et alignement.
- Interface en français et en anglais, mode clair et sombre, icône pensée pour macOS 26, fenêtre À propos et mises à jour Sparkle.

## 🛠️ Compiler depuis les sources

Prérequis : macOS 26 ou plus récent, les outils en ligne de commande de Xcode, [Rust](https://rustup.rs) et [Node.js](https://nodejs.org).

```bash
git clone https://github.com/Aervorn/MacOS_Nuvora.git
cd MacOS_Nuvora
npm install
npm run tauri dev          # version de développement
cargo test --workspace     # tests Rust
npm test                   # tests de l'interface
```

Une version de développement travaille dans `~/Library/Application Support/Nuvora-dev/` et ne fait que lire la bibliothèque de l'app publiée (elle propose de l'importer). Elle ne se met jamais à jour.

```
crates/nuvora-core/      modèle et logique, sans disque ni interface (testé) : éléments, liens, conteneurs, étiquettes, historique
crates/nuvora-storage/   tout ce qui touche au disque (testé) : bibliothèque, canvas, fichiers importés, aperçus des liens, réglages
src-tauri/               l'app Tauri : commandes, menus, dossier des données, transcription des notes vocales (framework Speech)
src/                     l'interface (React, TypeScript)
swift/                   l'ancienne version Swift (0.1.0), gardée pour référence (tag swift-final)
Design/                  calques de l'icône, fond du DMG et les scripts qui les génèrent
scripts/release.sh       fabrique une version : DMG, mise à jour Tauri et appcast Sparkle pour la 0.1.0
```

Les textes de l'interface sont écrits en français dans le code ; leur traduction anglaise est dans `src/locales/en.json`. Les notes de développement sont dans [TAURI.md](TAURI.md).

Pour fabriquer une version comme celles publiées, `scripts/release.sh` vérifie les numéros de version, lance les tests, compile l'app universelle, vérifie sa signature et crée l'image disque. Il demande [create-dmg](https://github.com/create-dmg/create-dmg) (`brew install create-dmg`), un certificat de signature (son nom est en haut du script), la clé qui signe les mises à jour Tauri et l'outil `sign_update` de Sparkle, qui signe encore la mise à jour proposée à la version 0.1.0.

## 🤝 Contribuer et signaler un problème

Les signalements de bugs, les idées et les pull requests sont les bienvenus !

- **Un bug ?** [Ouvre un ticket](https://github.com/Aervorn/MacOS_Nuvora/issues/new) avec ta version de macOS, ce que tu as fait et ce qui s'est passé. Une capture d'un canvas de test aide beaucoup.
- **Une pull request ?** Garde-la centrée sur un seul changement, et vérifie que les tests passent (`cargo test --workspace` et `npm test`). Écris les textes de l'interface en français dans le code et ajoute leur traduction anglaise dans `src/locales/en.json`.

## ⚠️ Avertissement

Nuvora est fourni **« tel quel », sans aucune garantie**. Garde des sauvegardes de ce qui compte (Time Machine couvre le dossier de Nuvora). L'auteur ne peut être tenu responsable d'une perte de données ou de tout autre dommage.

## 📄 Licence

Nuvora est distribué sous [licence MIT](LICENSE).

Fait avec [Tauri](https://tauri.app) (licence MIT ou Apache 2.0). La version 0.1.0 se met à jour avec [Sparkle](https://sparkle-project.org), distribué sous licence MIT.
