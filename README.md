# PDF Editor (Rust, lightweight, Windows)

A desktop application in the style of Adobe Reader: read PDFs, add text, delete pages, and add a signature (drawn or imported).

Written in **pure Rust** (egui/eframe for the interface, pdfium for rendering, lopdf for editing). No embedded browser, no heavy runtime: the final executable is only a few MB and starts instantly.

## 1. Install Rust (once only)

If you haven't already, install Rust via the official installer:
[https://rustup.rs](https://rustup.rs) (download `rustup-init.exe`, run it, leave the options at their defaults). Then restart your terminal.

Verify in a terminal (PowerShell or cmd):
```
rustc --version
cargo --version
```

## 2. Get the PDF rendering engine (pdfium.dll)

The application uses **pdfium** (Google/Chrome's PDF engine) to display pages. You need the `pdfium.dll` file:

1. Go to [https://github.com/bblanchon/pdfium-binaries/releases](https://github.com/bblanchon/pdfium-binaries/releases)
2. Download the archive matching Windows x64, for example `pdfium-win-x64.tgz` (take the "release" version, not "debug").
3. Extract the archive and retrieve the `bin/pdfium.dll` file.
4. Copy this file **to the project root** (next to `Cargo.toml`) for development, and later **next to the final executable** (`pdf_editor_rs.exe`) for distribution.

## 3. Build

In the project folder:

```
cargo build --release
```

The first build takes a few minutes (it downloads and compiles all dependencies). Subsequent builds are much faster.

The executable is then located at:
```
target\release\pdf_editor_rs.exe
```

**Important**: copy `pdfium.dll` into `target\release\` next to the exe (or into the same folder as the exe once you move it elsewhere).

## 4. Run

Double-click `pdf_editor_rs.exe` (with `pdfium.dll` next to it), or:
```
cargo run --release
```

## Features

- **Open / Save / Save As** a PDF
- **Navigation** between pages, **zoom**
- **Add text**: choose the tool, click on the page, type your text, choose size and color
- **Delete a page**: choose the tool, confirm the deletion
- **Signature**:
  - Draw it with the mouse, or import an image (PNG/JPEG)
  - Adjust its width, click on the page to place it
  - The background is transparent (the drawn signature has no white rectangle)

## Code structure

- `src/main.rs` — entry point, launches the window
- `src/app.rs` — the entire interface and interactions (egui)
- `src/pdf_edit.rs` — PDF modification (lopdf): page deletion, text addition, image addition
- `src/pdf_render.rs` — page rendering to an image for display (pdfium)

## Possible improvement ideas

- Drag-and-drop a PDF onto the window to open it
- Reorder pages (drag-and-drop in a thumbnails panel)
- Page rotation
- Merge multiple PDFs / extract a page range
- Annotations (highlighting, shapes, comments)
- Text search within the document
- Undo/redo history
- Password protection / encryption on save

Let me know if you'd like me to add any of these features.

## Note on verification

This project was developed and verified with a real Rust compiler (all type errors encountered during development were fixed). The final full build (with the real pdfium engine) must be done on your machine with a recent Rust installed via rustup — this is the normal and recommended setup, no manual installation of any particular version is required.


# Éditeur PDF (Rust, léger, Windows)

Application de bureau type Adobe Reader : lecture de PDF, ajout de texte,
suppression de pages, ajout de signature (dessinée ou importée).

Écrite en **Rust pur** (egui/eframe pour l'interface, pdfium pour le rendu,
lopdf pour l'édition). Pas de navigateur embarqué, pas de runtime lourd :
l'exécutable final fait quelques Mo et démarre instantanément.

## 1. Installer Rust (une seule fois)

Si ce n'est pas déjà fait, installe Rust via l'installateur officiel :
https://rustup.rs (télécharge `rustup-init.exe`, lance-le, laisse les options
par défaut). Redémarre ensuite ton terminal.

Vérifie ensuite dans un terminal (PowerShell ou cmd) :
```
rustc --version
cargo --version
```

## 2. Récupérer le moteur de rendu PDF (pdfium.dll)

L'application utilise **pdfium** (le moteur PDF de Google/Chrome) pour
afficher les pages. Il te faut le fichier `pdfium.dll` :

1. Va sur https://github.com/bblanchon/pdfium-binaries/releases
2. Télécharge l'archive correspondant à Windows x64, par exemple
   `pdfium-win-x64.tgz` (prends la version "release", pas "debug").
3. Extrais l'archive et récupère le fichier `bin/pdfium.dll`.
4. Copie ce fichier **à la racine du projet** (à côté de `Cargo.toml`) pour
   le développement, et plus tard **à côté de l'exécutable final**
   (`pdf_editor_rs.exe`) pour la distribution.

## 3. Compiler

Dans le dossier du projet :

```
cargo build --release
```

La première compilation prend quelques minutes (elle télécharge et compile
toutes les dépendances). Les suivantes sont beaucoup plus rapides.

L'exécutable se trouve ensuite dans :
```
target\release\pdf_editor_rs.exe
```

**Important** : copie `pdfium.dll` dans `target\release\` à côté de l'exe
(ou dans le même dossier que l'exe une fois que tu le déplaces ailleurs).

## 4. Lancer

Double-clique sur `pdf_editor_rs.exe` (avec `pdfium.dll` à côté), ou :
```
cargo run --release
```

## Fonctionnalités

- **Ouvrir / Enregistrer / Enregistrer sous** un PDF
- **Navigation** entre pages, **zoom**
- **Ajouter du texte** : choisis l'outil, clique sur la page, tape ton texte,
  choisis taille et couleur
- **Supprimer une page** : choisis l'outil, confirme la suppression
- **Signature** :
  - Dessine-la à la souris, ou importe une image (PNG/JPEG)
  - Ajuste sa largeur, clique sur la page pour la placer
  - Le fond est transparent (la signature dessinée n'a pas de rectangle blanc)

## Structure du code

- `src/main.rs` — point d'entrée, lance la fenêtre
- `src/app.rs` — toute l'interface et les interactions (egui)
- `src/pdf_edit.rs` — modification du PDF (lopdf) : suppression de page,
  ajout de texte, ajout d'image
- `src/pdf_render.rs` — rendu des pages en image pour l'affichage (pdfium)

## Idées d'améliorations possibles

- Glisser-déposer un PDF sur la fenêtre pour l'ouvrir
- Réorganiser l'ordre des pages (glisser-déposer dans un panneau miniatures)
- Rotation de page
- Fusionner plusieurs PDF / extraire une plage de pages
- Annotations (surlignage, formes, commentaires)
- Recherche de texte dans le document
- Historique annuler/rétablir
- Protection par mot de passe / chiffrement à l'enregistrement

Dis-moi si tu veux que j'ajoute l'une de ces fonctionnalités.

## Remarque sur la vérification

Ce projet a été développé et vérifié avec un vrai compilateur Rust (toutes
les erreurs de type rencontrées pendant le développement ont été corrigées).
La compilation finale complète (avec le vrai moteur pdfium) doit être faite
chez toi avec un Rust récent installé via rustup — c'est la configuration
normale et recommandée, aucune installation manuelle de version particulière
n'est nécessaire.
