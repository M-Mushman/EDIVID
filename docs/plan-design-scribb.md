# EDIVID : reprise de toute l'interface au design system de SCRIBB

Plan écrit le 2026-12-10. Rien n'est commencé dans le logiciel : seules les maquettes existent
(`design/maquettes/scribb/`, servies sous `/maquettes/index.html`).

## Contexte

Décisions produit du 2026-12-10 : toute l'interface d'EDIVID reprend le design system de SCRIBB
(0.1.37, contrat de design KARAYAN 1.4.0) ; maquettes d'abord (faites, cinq écrans) ; thème « Nuit »
par défaut ; les recettes manquantes ont été demandées à laptop, qui a répondu le soir même
(`~/depot-laptop/scribb-recettes-2/`, message Nexus 7d210645).

Ce que la réponse de laptop change par rapport aux maquettes :

- **« Nuit » n'est pas un thème de SCRIBB.** C'est la palette de base des feuilles, celle qui
  s'applique quand aucun thème n'est choisi. SCRIBB ne la montre jamais : un poste neuf démarre en
  thème Mer, sombre. Voir l'arbitrage 1.
- **SCRIBB n'a ni étiquette ni ligne d'aide visibles** au-dessus de ses champs : chez lui, tout texte
  visible est un bouton, le nom du champ est dans le champ lui-même. Voir l'arbitrage 2.
- **Les champs, cartes, fenêtres et bulles de SCRIBB ne sont pas des recettes** mais des assemblages
  de classes utilitaires (Tailwind). Laptop a joint la feuille compilée de toute l'application
  (327 Ko) et le balisage exact de chaque élément (`balisage.md`).
- **N'existent pas dans SCRIBB**, donc à créer pour EDIVID : curseur de valeur, barre de progression,
  notification temporaire, sélecteur segmenté, onglets complets, champ de recherche avec loupe.
  Laptop propose de les reprendre ensuite dans le jeu commun.
- Le jeu d'icônes reçu est réparé (le défaut venait de l'export). Sur les seize icônes dessinées
  pour les maquettes, deux existaient déjà sous un autre nom ; laptop attend les quatorze autres en
  SVG pour les ajouter à la famille de SCRIBB.

## Arbitrages tranchés (décision produit du 2026-12-10)

1. **Thème : Mer, sombre par défaut.** Le thème de base de SCRIBB, entretenu chez laptop ; le clair
   reste au bouton (soleil / lune). Nuit est abandonné.
2. **Étiquettes et aides : en infobulles.** L'aide d'un réglage passe dans l'infobulle du réglage
   (un ⓘ le signale) ; l'étiquette d'un champ de saisie devient son texte d'attente et son infobulle.
   Les deux restent lues par les lecteurs d'écran. Restent visibles : les titres des réglages, les
   étiquettes des listes déroulantes et des curseurs (elles portent la valeur), les messages d'état
   et les textes qui expliquent un bloc entier.
3. **Polices : celles de SCRIBB.** Nunito pour les titres et les boutons, Overused Grotesk pour le
   texte (Inter et Fira Code en appoint). Espacement des mots élargi (0,12 em) : l'espace d'Overused
   Grotesk collait les mots aux petites tailles.
4. **Pas de choix de thème** proposé dans EDIVID.

## Réalisation (nuit du 2026-12-10)

Faite en une passe, sans suivre les tranches une à une : feuilles SCRIBB vendorisées dans
`web/design/scribb/` (exclues de l'analyse du contrat), `style.css` branché sur leurs jetons (les
noms d'EDIVID et du contrat sont des alias), recettes SCRIBB pour les boutons, icônes du jeu SCRIBB
(26 remplacées ; les autres, propres à EDIVID, gardent leur dessin au même trait). Les listes
déroulantes restent natives, dessinées au style du kit.

## État des lieux du front

- `web/app.js` : 4 832 lignes, sans framework, l'interface est construite par une fabrique `h()`.
  128 boutons, 157 appels d'icône (54 icônes propres à EDIVID), 42 champs, 19 listes natives,
  10 cases à cocher, 8 curseurs, 6 zones de texte, 6 blocs repliables, 27 cartes, 15 fenêtres,
  139 notifications (une seule fonction), 3 menus contextuels.
- `web/style.css` : 995 lignes, 691 règles, 215 classes. Le contrôle du contrat y relève 441 des
  473 écarts du dépôt (390 sur l'échelle, 76 couleurs en dur) : la reprise est l'occasion de les
  résorber.
- **Collisions de noms** avec SCRIBB : les classes `.btn` et `.menu` existent des deux côtés, et les
  variables `--accent`, `--surface`, `--primary` aussi, avec un sens différent (chez EDIVID
  `--accent` est le rose d'action ; chez SCRIBB c'est le bleu des états, le rose s'appelle
  `--primary`). On ne peut donc pas charger les feuilles de SCRIBB à côté des anciennes et migrer
  bouton par bouton : les boutons basculent tous ensemble.
- Hors périmètre : ce qui est dessiné **dans** la vidéo (sous-titres, habillage, textes, PostProd en
  direct) reste tel quel ; ce sont des images du montage, pas de l'interface. Le serveur Rust n'est
  pas modifié.

## Principes

- **Pas de Tailwind, pas de feuille compilée dans EDIVID.** Les feuilles sources de SCRIBB (palette,
  thèmes, matière, recettes) sont copiées telles quelles dans `web/design/scribb/`, avec leurs
  sommes de contrôle et la version de SCRIBB, pour pouvoir les mettre à jour à chaque envoi de
  laptop sans les avoir retouchées. La feuille compilée ne sert que de référence pour lire les
  valeurs exactes.
- **Une seule feuille propre à EDIVID**, `web/design/edivid.css`, qui remplace `style.css` au fil des
  tranches. Elle contient ce que SCRIBB n'a pas en recette : champ, étiquette, aide, panneau,
  fenêtre, bulle, notification, curseur, progression, segmenté, lecteur, timelines, phrases. Chaque
  règle ne lit que la palette et la matière de SCRIBB : aucune couleur, aucun rayon, aucune ombre en
  dur. Les valeurs sont celles du balisage de laptop.
- **Ce qu'EDIVID crée est proposé à SCRIBB** (curseur, progression, notification, segmenté,
  étiquette et aide, quatorze icônes), pour que le jeu commun grandisse au lieu de diverger.
- **Rien ne part en production à moitié fait.** Aujourd'hui toute modification du front est servie
  aussitôt. La reprise se fait sur une branche, dans un dossier à part, servie par une seconde
  instance d'EDIVID (port 8040, même code d'accès, copie des projets, aucun rendu ni carte
  graphique). Chaque tranche est vue là, puis fusionnée d'un bloc. Revenir en arrière = annuler la
  fusion ; les projets et le serveur ne sont pas touchés.
- **Une tranche n'est finie que prouvée** : tests de comportement dans le navigateur, captures des
  cinq écrans en sombre et en clair comparées aux maquettes, aucun écart nouveau au contrat, aucune
  erreur de console, dans Chromium **et** Firefox.

## Tranches

### Tranche 0 — Socle (petite ; rien de visible)

- Branche `design-scribb`, dossier de travail à part, instance d'aperçu sur le port 8040 ouverte au
  tailnet.
- Les tests de l'interface quittent le dossier temporaire où ils vivent aujourd'hui et entrent dans
  le dépôt (`tests/ux/`) : les 27 contrôles de l'éditeur de phrase, ceux de la recherche, de la
  vitesse et du plein écran. Ils sont réécrits pour ne plus dépendre des noms de classes qui vont
  changer.
- Firefox ajouté aux navigateurs de test (il manque sur azoth ; c'est aussi ce qui a empêché de
  vérifier le plein écran).
- Copie des feuilles et des polices de SCRIBB dans `web/design/scribb/`, avec leur registre de
  versions. Mise à jour du jeu d'icônes réparé.
- Contrat de design : passage du dépôt à la version 1.4.0 ; déclaration des écarts (couleurs en dur
  des feuilles de SCRIBB, polices hors contrat si l'arbitrage 3 est retenu) au registre, et besoin
  `[DESIGN]` posté au VPS pour que la matière de SCRIBB devienne une pièce du contrat plutôt qu'une
  exception. Question à laptop : comment le dépôt de SCRIBB passe-t-il lui-même ce contrôle ?
- Contrôle des contrastes de la palette Nuit, en sombre et en clair (arbitrage 1).
- Envoi à laptop des quatorze icônes en SVG.

### Tranche 1 — Peau, boutons, icônes (grosse ; tout change d'aspect d'un coup)

- Chargement de la palette et de la matière ; thème posé avant l'affichage ; les variables locales
  d'EDIVID sont renommées pour lever la collision, puis branchées sur la palette de SCRIBB.
- Les 128 boutons passent aux recettes de SCRIBB (principal, secondaire, fantôme, danger, icône,
  tailles), avec leurs états : enfoncé, désactivé, action attendue.
- Les 54 icônes d'EDIVID sont remplacées par la famille de SCRIBB et ses quatorze ajouts.
- Fond, texte, polices, anneau de focus.
- À la fin de cette tranche, tout le logiciel a déjà la couleur et les boutons de SCRIBB ; les
  panneaux et les champs sont encore à l'ancienne forme.

### Tranche 2 — Surfaces et navigation (moyenne)

- Panneaux et cartes (27), leurs en-têtes numérotés, le bandeau du haut, le parcours en cinq étapes.
- Écrans de connexion et d'accueil (cartes de projet, les quatre étapes).
- Pastilles d'état, notes d'information.

### Tranche 3 — Formulaires et réglages (grosse)

- Champs (42), zones de texte (6), champ de recherche, étiquettes et aides (arbitrage 2).
- Les 19 listes natives deviennent le bouton à menu de SCRIBB, par une seule fonction commune.
- Cases à cocher et choix (10), interrupteurs, blocs repliables (6) en accordéons à voyant.
- À créer : curseur de valeur (8 usages, surtout la PostProd), sélecteur segmenté, onglets.
- Écran Paramètres ; panneau de droite (Réglages, Médias, Textes, PostProd).

### Tranche 4 — L'atelier (grosse)

- Panneau 3 : barre d'outils en plaque de verre, recherche, phrases (voyant du style de coupe,
  phrase choisie, mots en emphase, retirés, trouvés, lus), parties.
- Panneau 2 : outils du lecteur, bouton plein écran, timelines, légende, chiffres du montage.
- Panneau 1 : zone de dépôt, rangées de rushs, avancement des téléversements.

### Tranche 5 — Fenêtres, menus, messages (moyenne)

- Les 15 fenêtres passent à la fenêtre de SCRIBB (vraie fenêtre modale du navigateur : focus tenu,
  Échap, voile flouté), dont l'éditeur de phrase.
- Menus contextuels aux menus de SCRIBB.
- À créer : notification temporaire (une fonction, 139 appels), barre de progression.
- Assistant : bulles, suggestions, zone de saisie ; barre d'actions du bas.

### Tranche 6 — Finitions et ménage (moyenne)

- Passage complet en clair ; petits écrans ; mouvement réduit.
- États vide, chargement et erreur de chaque liste et de chaque formulaire ; parcours entier au
  clavier.
- Suppression de `style.css` et des règles mortes ; objectif : plus aucun écart au contrat dans
  l'interface, hors ceux déclarés à la tranche 0.
- Envoi à laptop des recettes créées pour le jeu commun ; mise à jour de la documentation ; retrait
  ou mise à jour des maquettes.

L'ordre des tranches 2 à 5 peut changer ; la 1 doit passer en premier (collision des noms) et la 6
en dernier.

## Risques connus

- **Navigateurs.** SCRIBB tourne dans une seule fenêtre embarquée ; EDIVID est ouvert dans Firefox,
  Chrome et Safari sur iPhone. Les feuilles emploient des fonctions récentes (mélanges de couleurs,
  requêtes de conteneur, animations d'entrée). D'où Firefox dans les tests dès la tranche 0 ; Safari
  ne peut pas être testé sur azoth et restera une vérification à la main.
- **Flou des plaques.** La matière de SCRIBB floute ce qui passe sous les barres et l'assistant.
  Sur la page de l'atelier, avec la vidéo et la PostProd en direct, cela peut coûter en fluidité :
  mesure à la tranche 4, et plaque opaque si nécessaire.
- **Densité.** Les boutons de SCRIBB sont plus bas (32 px contre 34 à 42) et son texte plus petit
  (14 px contre 15). L'atelier y gagne de la place ; à vérifier sur les grands boutons du bas.
- **Dérive.** SCRIBB continue d'évoluer. Les feuilles copiées portent leur version ; une mise à
  jour est un nouvel envoi de laptop, comparé fichier par fichier avant d'être adopté.
- **Palette Nuit**, non entretenue par SCRIBB (arbitrage 1).

## Ce que ce plan ne fait pas

- Aucun changement de comportement, de disposition des panneaux ou de vocabulaire, hors ce que les
  maquettes montrent déjà (« 1 phrase choisie » en tête de la ligne des réglages).
- Aucun rendu, aucun aperçu, aucun usage de la carte graphique.
- Pas de traduction en anglais (règle du contrat non tenue aujourd'hui, hors sujet ici).
