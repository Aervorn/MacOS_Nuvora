<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="Design/Nuvora-icon-dark.svg" />
    <img src="Design/Nuvora-icon.svg" width="128" alt="Nuvora icon" />
  </picture>
</p>

<h1 align="center">Nuvora</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Nuvora/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Nuvora?label=version&color=6C4DF6" alt="Latest version" /></a>
  <img src="https://img.shields.io/badge/macOS-26%2B-1E1748?logo=apple&logoColor=white" alt="macOS 26+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universal-12A8C2" alt="Universal app" />
  <img src="https://img.shields.io/badge/100%25-local-FFC85C" alt="100% local" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2DD4BF" alt="MIT License" /></a>
</p>

<p align="center">
  🇬🇧 English · <a href="README.fr.md">🇫🇷 Français</a>
</p>

---

Nuvora gives you **infinite canvases** on macOS to lay out your ideas: text notes, free text, emojis, voice notes, images, videos, documents and web links, connected with arrows and grouped in containers you can collapse.

It's **100% local**: no account, no cloud, no telemetry. Your canvases live in a folder on your Mac, organized in folders, in a native interface in light or dark mode with several color themes, in English or French.

> [!NOTE]
> **Built with the help of AI.** Nuvora is a personal project I built with [Claude](https://claude.ai), Anthropic's AI assistant: my skills alone wouldn't have been enough to code it entirely by myself. I decided what the app should do, made the design choices and tested every version; Claude wrote a large part of the code. Just being upfront about it.

## 📸 Screenshots

<p align="center">
  <img src="docs/screenshots/canvas.jpg" width="800" alt="A canvas with a container, links and the details panel" />
</p>

<p align="center">
  <img src="docs/screenshots/notes.jpg" width="800" alt="The full Markdown note editor" />
</p>

<p align="center">
  <img src="docs/screenshots/tags.jpg" width="800" alt="Tags on cards, with the canvas filtered by a tag" />
</p>

<p align="center">
  <img src="docs/screenshots/links.jpg" width="800" alt="Choosing the type of the next links" />
</p>

<p align="center">
  <img src="docs/screenshots/palette.jpg" width="800" alt="The ⌘K search palette" />
</p>

<p align="center">
  <img src="docs/screenshots/icons.jpg" width="800" alt="The icon picker of a canvas" />
</p>

## ✨ Features

### ♾️ Infinite canvas

- Move around with two fingers (or the scroll wheel), zoom by pinching or with **⌘ + scroll**, hold **Space** and drag to pan. A two-finger double-tap shows everything.
- **⌘1** shows everything (or the selection), **⌘0** goes back to 100%, **⌘+ / ⌘−** zoom in and out.
- Select by clicking, with **⇧** to add, or by drawing a rectangle on the background. Move with the mouse or the arrow keys (**⇧** for bigger steps), resize from any side or corner.
- A **floating bar** at the bottom adds every kind of item and sets the type of the links; a **minimap** in the bottom-right corner shows the whole canvas and moves the view when you click or drag in it.
- The header shows the number of cards and containers, whether the canvas is saved, and the colors for the selection.
- **Hand mode** (H) pans by dragging anywhere, handy with a mouse; V goes back to selecting.
- A **details panel** on the right shows the selected item: its actions, its tasks, the canvases it appears on, and its **children** (arrows leaving it), **parents** (arrows reaching it) and **siblings** (links without an arrow). Click one to center the view on it.
- **Alignment guides**: while you move or resize an item, it snaps to the edges and centers of the items around it, and to equal spacing, with guide lines drawn on the canvas. Hold **⌘** to move freely. Or use the dot or line grid and snap to the grid instead.
- Full undo and redo (**⌘Z / ⇧⌘Z**).

### 🔗 Links between items

- Hover over an item and drag one of the small dots on its four sides onto another one: the link follows the items when they move.
- Each link has a **direction** (none, →, ←, ↔), a solid, dashed or dotted line, a color and an optional **label** (double-click the link). Choose the type of the next links in the floating bar; select a link to change it there. A canvas can mix every type.
- **⌘L** connects the two selected items.

### 📦 Containers

- **⌘G** groups the selection in a container; items dropped inside a container belong to it and move with it. Containers can be nested.
- A container can be **shared between canvases**: right-click it in the sidebar's Containers list and add it to the open canvas, either synced (a change made in one canvas shows in the others the next time they open) or as an independent copy.
- Click the chevron to **collapse** a container: its content is hidden, the header shows how many items it holds and of which kinds, and links to hidden items now point to the container.
- **⇧⌘G** ungroups (the content stays).

### 🏷️ Tags

Give any card one or more **tags** from the details panel or the context menu, on several cards at once. Each tag has its own color, chosen automatically and editable. A filter fades out the cards without the chosen tag, and **⌘K** finds cards by tag.

### 📝 Text notes

Double-click the background to write. Notes are written in **Markdown**: headings, lists, quotes, code blocks, `**bold**`, `*italic*`, `` `code` ``, `[links](https://…)`, and **tasks** (`- [ ] to do`) you tick straight on the canvas, with their progress shown on the note. Notes grow to show all their text. A **formatting bar** appears while you edit (bold, italic, code, heading, lists, tasks, quote, link), and a **full editor** (floating, movable) offers the Markdown code and a rendered preview. Nine colors.

### ✏️ Free text and emojis

- **Free text** (**⌥⌘6**): Markdown written straight on the canvas, with no card around it. Four sizes, from small to extra large; you set its width and its height follows the text. Its color tints the characters.
- **Emojis** (**⌥⌘7**): pick one in the built-in picker (search by name or keyword, recent emojis, categories) and place it on the canvas, with no card. Resize it from its corners; double-click it to swap it for another.
- Both behave like cards: links, tags, containers.

### 🖍️ Highlighter

**⌥⌘8** lays a see-through colored strip you move, resize and recolor, over anything on the canvas. Clicks go through it: grab it by its edge. It has no links and doesn't follow what it covers; select both to move them together.

### 📤 Export as PNG or PDF

Export the whole canvas, or just the selection, as a **PNG image** or a **one-page PDF** sized to the content, with a plain background (header button, File menu, context menu or **⌘K**). Very large canvases are scaled down.

### 🎙️ Voice notes

- Record straight from Nuvora (**⌥⌘2**): live level meter, then the note appears on the canvas.
- Preview of the content: **waveform** you can click to jump to a moment, duration, and **transcript** made **on your Mac** by macOS speech recognition (nothing is sent online). Audio files you import become voice notes too.
- Create a text note from a transcript in one click.

### 🖼️ Images and videos

Drop them from the Finder, paste them (**⌘V**), or add them with **⌥⌘3**. Give them a **name** (right-click › Rename…) to find them more easily: it is shown on the image and found by the search. Images keep their proportions; videos show a frame and their duration, and play in Quick Look.

### 📄 Documents

PDF, Word, Excel, PowerPoint, Keynote, Pages, text… with a **preview of their first page** (Quick Look), file type, page count (PDF) and size. Double-click for Quick Look, or open them in their app.

### 🌐 Web links

Paste an address or use **⌥⌘4**: Nuvora shows a card with the page's **title, image and site icon**, read once from the site itself and kept with the canvas. Turn it off in Settings if you'd rather no page is ever loaded.

### 🗂️ Canvases and folders

As many canvases as you like, sorted in **folders and subfolders** in the sidebar. Drag a canvas or a folder onto a folder to move it, duplicate, rename. Each canvas can have its own **icon**: a tinted symbol, any emoji, or an image of yours. **⌘K** opens a palette that finds canvases by name and by content (notes, transcripts, file names, links, link labels) and runs commands. A **Containers** list gathers the containers of every canvas: click one to jump to it. The sidebar collapses to a bar of icons. Deleted canvases go to the macOS Trash.

### 📥 Quick capture and Inbox

- From **any app**, **⌃⌥⌘N** opens a small window to jot down an idea (Markdown, or a web address), and **⌃⌥⌘S** saves the tab shown in your browser (Safari, Chrome, Vivaldi, Arc, Brave, Edge, Opera, Firefox, Zen…). Both shortcuts can be changed in **Settings**.
- Everything lands in the **Inbox** canvas, pinned at the top of the sidebar (shown even when empty, if you like).
- Right-click › **Send To** moves cards to another canvas (**Copy To** copies them), with their content, the links between them and their files.

### 🕒 Timeline

**⌘Y** (or **Timeline** at the top of the sidebar) shows every card of the library by day of creation, as thumbnails or as a list with a full preview: text, images, PDFs, videos, voice notes. Filter by canvas, period and tag; click a card to open it in its canvas.

### 🤖 AI apps (MCP)

Turn on **Settings › AI app connection**: while Nuvora is open, Claude Desktop, Claude Code or any other MCP-compatible app can search, read, create, edit and delete cards, link them and draw diagrams. Only from your Mac, with a token you control; changes to the open canvas can be undone with **⌘Z**. Settings give you the command for Claude Code and the configuration for Claude Desktop.

### 📤 Markdown export and import

**File › Export as Markdown…** writes a canvas as a folder you can open in Obsidian: one `.md` file per card (with its tags), its files, an overview and its full layout. **Import a Markdown Folder…** brings it back as it was, with the changes made elsewhere, or turns any folder of Markdown notes into a canvas.

### 💾 Saving

Canvases are saved continuously by default. In **Settings** you can save every 1 to 30 minutes instead, or turn autosave off and save with **⌘S**. In every case the canvas is saved when you switch to another one and when you quit.

### 🎨 Appearance

Light, dark or macOS appearance (the Dock icon follows it), several **color themes**, and your choice of **fonts** for the interface and for the canvas. Settings open with **⌘,** inside the window. Files are shown in the Finder or in the app that replaces it on your Mac (detected automatically, or chosen in Settings).

## 🧩 Compatibility

**macOS 26 (Tahoe) or later**, on Apple Silicon and Intel Macs. Interface in English and French (follows macOS, or can be chosen in Settings).

## ⌨️ Keyboard shortcuts

| Action | Shortcut |
|---|---|
| New canvas / new folder | ⌘N / ⇧⌘N |
| Note · voice note · file · link · container | ⌥⌘1 · ⌥⌘2 · ⌥⌘3 · ⌥⌘4 · ⌥⌘5 |
| Free text · emoji · highlighter | ⌥⌘6 · ⌥⌘7 · ⌥⌘8 |
| Quick capture: idea · browser tab (from any app, can be changed) | ⌃⌥⌘N · ⌃⌥⌘S |
| Timeline | ⌘Y |
| Paste onto the canvas (files, image, address, text) | ⌘V |
| Duplicate · group · ungroup · connect two items | ⌘D · ⌘G · ⇧⌘G · ⌘L |
| Bring to front · send to back | ⇧⌘] · ⇧⌘[ |
| Show all · actual size · zoom in · zoom out | ⌘1 · ⌘0 · ⌘+ · ⌘− |
| Edit the selected item / stop editing | ↩ / Esc or ⌘↩ |
| Save | ⌘S |
| Delete | ⌫ |
| Search and commands | ⌘K |
| Hand mode · selection mode | H · V |
| Move around the canvas | Hold Space and drag |
| Settings | ⌘, |

## 🔐 Required permissions

| Permission | Why | When |
|---|---|---|
| **Microphone** | Recording voice notes. | The first time you record. |
| **Speech recognition** | Transcribing voice notes, on your Mac. | The first transcript (can be turned off in Settings). |
| **Automation** | Reading the browser tab you save with ⌃⌥⌘S (Safari, Chrome, Vivaldi, Arc, Brave, Edge). | The first time for each browser. |
| **Accessibility** | Reading the address bar of browsers that can't be scripted (Opera, Firefox, Zen). | The first tab saved from one of them. |

If a transcript language isn't available on your Mac yet, download it by turning on Dictation in **System Settings › Keyboard**.

## 🔒 Privacy

Nuvora collects nothing and sends nothing about you: no account, no analytics, no tracking. Your canvases and their files stay on your Mac, in `~/Library/Application Support/Nuvora/` (Time Machine backs them up with the rest of your Mac). Imported files are copied into the canvas, so it stays complete even if the original moves.

The only network requests are:

- the preview of a web link you add (title, image and icon read from that site, once; can be turned off);
- updates (this GitHub repository).

The MCP server for AI apps is off by default; once on, it only listens on your Mac (`127.0.0.1`) and asks for a token.

Voice transcripts are made on your Mac: the audio never leaves it.

## 📥 Installation

1. Download `Nuvora-x.y.z.dmg` from the [latest release](https://github.com/Aervorn/MacOS_Nuvora/releases/latest).
2. Open it and drag **Nuvora** onto the **Applications** folder.
3. Launch Nuvora from your Applications folder.

> [!WARNING]
> **Nuvora isn't notarized by Apple.** It's signed with the author's own certificate, not with a paid Apple Developer account, so macOS blocks it the first time it's opened. This is expected; you only need to allow it once:
>
> 1. Open Nuvora: macOS says it can't verify it. Click **Done**.
> 2. Open **System Settings › Privacy & Security** and scroll down to the **Security** section.
> 3. Next to the message about Nuvora, click **Open Anyway**, then confirm with your password.
>
> If you prefer the Terminal: `xattr -dr com.apple.quarantine /Applications/Nuvora.app`
>
> You can check that the download is genuine by comparing its SHA-256 checksum (`shasum -a 256 Nuvora-x.y.z.dmg`) with the one given in the release notes.

## 🔄 Updating

Nuvora checks for a new version each time it opens, then every 24 hours. No window opens by itself: the **Updates** row at the bottom of the sidebar shows a dot and the new version number. Click it to read what's new, then **Install and restart**. The row then shows the progress of the download.

To check yourself, click that row, use the Nuvora menu › **Check for Updates…**, or **Check now** in Settings › Updates, where you can also turn off the automatic check.

Before restarting, Nuvora finishes and saves what you're writing or recording. If it can't (disk full…), it doesn't restart and tells you why; then click **Restart Nuvora** to try again, without downloading anything again. Your canvases and settings are kept.

> [!NOTE]
> Nothing is installed without your consent. Updates are signed, and Nuvora refuses any file that wasn't signed by the author.

> [!NOTE]
> **Coming from 0.1.0?** Version 0.2.0 is a rebuild of Nuvora (Tauri, Rust and React instead of Swift). Version 0.1.0 offers it as a regular update. It keeps your canvases and settings, and makes a full copy of your library the first time it starts, in `~/Library/Application Support/Nuvora (sauvegardes)/`.

## 📝 Changelog

### 0.5.4
- **Updates**: Nuvora now checks for a new version each time it opens, then every 24 hours, even after the Mac has been asleep. Your previous choice about automatic checks is kept.
- **Updates**: the sidebar row shows the progress of the download. With the sidebar collapsed, a dot on the Settings icon tells you about an update.
- **Updates**: if your canvas couldn't be saved before restarting, click **Restart Nuvora** to try again, without downloading anything again. A voice note that couldn't be saved is kept and tried again.
- Fixed: after an update, Nuvora comes back to the front (starting with the next update).
- **Data safety**: if the list of your canvases can't be read, Nuvora rebuilds it from the canvases on your Mac, keeps the old file and tells you.
- **Data safety**: images and files a canvas no longer uses go to the Trash instead of being deleted for good.

### 0.5.3
- Improved: the two columns in **Settings** now have a similar height, even when the AI app connection is on.
- Improved: in **AI App Connection**, pick **Claude Code** or **Claude Desktop** to show only what you need to copy.

### 0.5.2
- New: an update opens in a **window** with its release notes, like in my other apps. Click “Update” at the bottom of the sidebar, or use **Nuvora › Check for Updates…**: you are no longer sent to Settings.
- New: that window shows the download progress, and you can close it without stopping the download.
- Improved: before relaunching, Nuvora finishes and saves what you are writing or recording. If it can't (full disk…), it doesn't relaunch and tells you why.
- Fixed: a failed check from the sidebar now shows the reason.
- Note: updating to this version still goes through Settings; the window appears from the next one.

### 0.5.1
- New: in Settings, **Appearance** and **Language** are now a single click. The first choice is called **System** in both: it follows macOS (French, otherwise English for the language).
- Important fix: duplicating a **synced container** could empty the original when the canvas was reopened. The copy is now independent.
- Fixed: after a failed save (full disk…), **⌘S** really tries again, and switching canvases no longer loses your changes.
- Fixed: a **voice note** being recorded is kept if you switch canvases, and recording no longer restarts by itself when you come back from Settings. Esc and ↩ work without clicking in the window.
- Fixed: undoing a change with ⌘Z no longer removes a transcript or link preview that arrived in the meantime, and clicking the open canvas again no longer clears its history.
- Fixed: closing the window quits Nuvora even after a **quick capture**; the capture window follows your language and theme, and keeps an idea you started if you click elsewhere.
- Fixed: **New Token** (AI app connection) no longer leaves the server stopped with a port error.
- Fixed: the **Timeline** shows the text of voice notes and updates after a capture; Markdown import keeps tags edited in Obsidian.
- Fixed: ⌘K and menu commands no longer act on a canvas hidden behind Settings or the Timeline.
- Improved: error messages, times and numbers show in the language of the app, and the **Inbox** takes its name in that language (unless you renamed it).
- Limitation: some errors keep a technical detail in English, provided by macOS.

### 0.5.0
- A **shared look** with my other apps (Navloom, Flux, Glypho, Vestora): same buttons, windows, About box, menus and colors, with consistent corner radii and text sizes.
- **Update notes** now show in the language of the app, with the same format as the other apps.
- Window backdrops are slightly darker, and canvas cards have rounder corners.

### 0.4.1
- The **Inbox** is no longer counted as a canvas in the library total (bottom of the sidebar) and in the ⌘K palette; its cards still count.

### 0.4.0
- **Highlighter** (⌥⌘8): a see-through band of color to move, resize and recolor over anything on the canvas; clicks go through it, grab it by its edge.
- **Export as PNG or PDF**: the whole canvas or just the selection, from the header button, the File menu, the context menu or ⌘K.

### 0.3.0
- **Free text and emojis** placed straight on the canvas, with no card (⌥⌘6, ⌥⌘7), with a built-in emoji picker.
- **Quick capture** from any app: an idea (⌃⌥⌘N) or the browser tab (⌃⌥⌘S), both into a new **Inbox** pinned at the top of the sidebar; shortcuts can be changed. Right-click › **Send To / Copy To** another canvas.
- **Timeline** (⌘Y): every card of the library by day, as thumbnails or as a list with a full preview, filtered by canvas, period and tag.
- **MCP server**: Claude Desktop, Claude Code and other AI apps can search, read, create, edit and link cards, and draw diagrams.
- **Markdown export and import** of a canvas, as a folder readable in Obsidian.
- **Alignment guides** while moving and resizing; the Dock icon follows light and dark mode; links can now be drawn from a selected card.

### 0.2.0
- Nuvora is rebuilt with Tauri, Rust and React: same features, same files. Your canvases and settings are kept, and a full copy of your library is made the first time it starts.
- New look: a lighter, denser interface, with sections in the sidebar, a header showing the save status with undo, redo and a light/dark switch, and restyled cards, containers and links.
- **Tags** on cards: one color per tag, added from the details panel or the context menu (several cards at once), a filter that fades out the other cards, and ⌘K search finds them.
- Web link previews read directly from the site; voice notes recorded and played inside the app, still transcribed on your Mac.
- Updates now go through Tauri's updater: this is the last version delivered by Sparkle.

### 0.1.0
- First version: infinite canvases organized in folders, text notes, voice notes with waveform and on-device transcript, images, videos, documents with preview, web links with preview.
- Links with direction, style, color and label; containers you can nest and collapse.
- Markdown notes with tasks, details panel, hand mode, color themes, canvas icons, ⌘K palette, list of containers.
- Floating bar, minimap, search by name and content, autosave continuously or every few minutes.
- Drag and drop and paste from the Finder and other apps, undo and redo, grid and snapping.
- Interface in English and French, light and dark mode, app icon for macOS 26, About window and Sparkle updates.

## 🛠️ Building from source

Requirements: macOS 26 or later, the Xcode command-line tools, [Rust](https://rustup.rs) and [Node.js](https://nodejs.org).

```bash
git clone https://github.com/Aervorn/MacOS_Nuvora.git
cd MacOS_Nuvora
npm install
npm run tauri dev          # development build
cargo test --workspace     # Rust tests
npm test                   # interface tests
```

A development build works in `~/Library/Application Support/Nuvora-dev/` and only reads the library of the published app (it offers to import it). It never updates itself.

```
crates/nuvora-core/      model and logic, without disk or interface (tested): items, links, containers, tags, history
crates/nuvora-storage/   everything on disk (tested): library, canvases, imported files, link previews, settings
src-tauri/               the Tauri app: commands, menus, data folder, voice transcription (Speech framework)
src/                     the interface (React, TypeScript)
swift/                   the previous Swift version (0.1.0), kept for reference (tag swift-final)
Design/                  icon layers, DMG background and the scripts that generate them
scripts/release.sh       builds a release: DMG, Tauri update and the Sparkle appcast for 0.1.0
```

Interface texts are written in French in the code; their English translation lives in `src/locales/en.json`. Developer notes are in [TAURI.md](TAURI.md).

To build a release like the published ones, `scripts/release.sh` checks the version numbers, runs the tests, builds the universal app, checks its signature and creates the disk image. It needs [create-dmg](https://github.com/create-dmg/create-dmg) (`brew install create-dmg`), a signing certificate (its name is at the top of the script), the key that signs Tauri updates and Sparkle's `sign_update`, which still signs the update offered to version 0.1.0.

## 🤝 Contributing & issues

Bug reports, ideas and pull requests are welcome!

- **Found a bug?** [Open an issue](https://github.com/Aervorn/MacOS_Nuvora/issues/new) with your macOS version, what you did and what happened. A screenshot of a test canvas helps a lot.
- **A pull request?** Keep it focused on one change, and make sure the tests pass (`cargo test --workspace` and `npm test`). Write interface texts in French in the code and add their English translation to `src/locales/en.json`.

## ⚠️ Disclaimer

Nuvora is provided **“as is”, without any warranty**. Keep backups of what matters (Time Machine covers Nuvora's folder). The author can't be held responsible for any data loss or other damage.

## 📄 License

Nuvora is released under the [MIT License](LICENSE).

Built with [Tauri](https://tauri.app) (MIT or Apache 2.0). Version 0.1.0 updates through [Sparkle](https://sparkle-project.org), released under the MIT License.
