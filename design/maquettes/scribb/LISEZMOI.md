# Maquettes d'EDIVID aux feuilles de SCRIBB

Cinq écrans — connexion, accueil, projet, éditeur de phrase, paramètres — redessinés avec le design
system de SCRIBB 0.1.37 (contrat KARAYAN 1.4.0, `karayan-design.lock`). Ce sont des maquettes
statiques : rien n'est branché sur le logiciel, les textes et les chiffres sont des exemples.

## Décisions (2026-12-10)

- Toute l'interface d'EDIVID reprend le design system de SCRIBB.
- Thème par défaut : Nuit, c'est-à-dire la palette de base des feuilles (aucun `data-theme-id`).
  Ce n'est pas un thème de SCRIBB, qui démarre en Mer : voir `docs/plan-design-scribb.md`, arbitrage 1.
- Les recettes demandées à laptop sont arrivées (`~/depot-laptop/scribb-recettes-2/`). Le plan de
  reprise est dans `docs/plan-design-scribb.md`.

## Voir

- Sur le serveur EDIVID : `/maquettes/index.html`.
- Le bandeau noir du haut n'appartient pas au logiciel : il change d'écran, de thème, et passe du
  sombre au clair. Les accordéons, interrupteurs, onglets, la liste « Style de coupe » et la
  sélection des phrases et des mots réagissent au clic ; un double-clic sur une phrase ouvre l'éditeur.
- `captures/` : les mêmes écrans en images.

## Ce qui vient de SCRIBB, tel quel

`css/` : palette et thèmes (`palette-global.css`, `ambiances.css`), matière (`matiere-strada.css`),
recettes (`buttons.css`, `menus.css`, `accordions.css`, `switch.css`, `choices.css`,
`bubble-toolbar.css`). Seules les lignes `@import` et `@plugin`, que le navigateur ne sait pas
suivre, ont été retirées des copies. `icones/sprite.svg` : les 87 icônes.

## Ce qui a été écrit pour EDIVID

`maquette.css` (classes `ev-`) : plaque d'un panneau, champ de saisie, gorge d'onglets, pastille,
note, rangée de rush, lecteur, timelines, phrase, assistant, fenêtre. Ces recettes ne lisent que la
palette et la matière de SCRIBB (aucune couleur, aucun rayon, aucune ombre en dur), mais SCRIBB a
sans doute les siennes pour les champs, les cartes, les fenêtres et les messages : elles n'étaient
pas dans l'extrait reçu.

Seize icônes manquaient au jeu (film, réglages, signet, baguette, texte, rognage, cible, séparer,
courriel, nuage, téléphone, vidéo, volume, loupe +, onde, HD) : elles sont dessinées dans la même
famille, dans `construire.py`. Deux ont un équivalent chez SCRIBB (scissors, search) ; laptop attend
les quatorze autres pour le jeu commun.

Polices : Nunito pour les titres et les boutons (licence OFL), Inter pour le texte.

## Modifier

`python3 construire.py` réécrit `index.html`.
