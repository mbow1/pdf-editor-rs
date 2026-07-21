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
