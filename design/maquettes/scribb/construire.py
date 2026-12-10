#!/usr/bin/env python3
"""Assemble index.html : les maquettes d'EDIVID aux feuilles de SCRIBB. Lancer : python3 construire.py"""
import random, re
from pathlib import Path

ICI = Path(__file__).parent
sprite = (ICI / "icones" / "sprite.svg").read_text()
# Le jeu reçu porte huit tracés abîmés (« z-m » au lieu de « zM ») : on les répare ici, la copie reste intacte.
symboles = "".join(re.findall(r"<symbol.*?</symbol>", sprite, re.S)).replace("z-m", "zM")

# Icônes qui manquent au jeu de SCRIBB, dessinées dans la même famille (grille 24, trait 1,8, arrondis).
PLUS = {
    "film": '<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M8 4v16M16 4v16M4 9h4M4 15h4M16 9h4M16 15h4"/>',
    "sliders": '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    "bookmark": '<path d="M7 4h10v16l-5-4-5 4z"/>',
    "wand": '<path d="M5 19 16 8M14 6l4 4M18 3v3M16.5 4.5h3M6 5v2M5 6h2M19 14v2M18 15h2"/>',
    "type": '<path d="M5 6h14M12 6v13M9 19h6"/>',
    "crop": '<path d="M7 3v14h14M3 7h14v14"/>',
    "target": '<circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>',
    "split": '<path d="M12 4v16M8 8l-4 4 4 4M16 8l4 4-4 4"/>',
    "mail": '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m4 7 8 6 8-6"/>',
    "cloud": '<path d="M7 18a4 4 0 0 1-.6-8A6 6 0 0 1 18 9.5a4.2 4.2 0 0 1-.5 8.5z"/>',
    "phone": '<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M11 18h2"/>',
    "video": '<rect x="3" y="6" width="18" height="12" rx="3"/><path d="m10 9.5 4.5 2.5-4.5 2.5z"/>',
    "volume": '<path d="M4 10v4h3l5 4V6l-5 4zM16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11"/>',
    "zoom": '<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2M8.5 11h5M11 8.5v5"/>',
    "wave": '<path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 10v4"/>',
    "hd": '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10v4M7 12h3M10 10v4M13 10v4h1.5a2 2 0 0 0 0-4z"/>',
}
for nom, trace in PLUS.items():
    symboles += (f'<symbol id="i-{nom}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" '
                 f'stroke-linecap="round" stroke-linejoin="round">{trace}</symbol>')


def ic(nom):
    return f'<svg class="ic" aria-hidden="true"><use href="#i-{nom}"/></svg>'


def btn(texte="", icone=None, classes="btn--secondary", attrs="", fin=None):
    seul = " btn--icon" if not texte else ""
    etiq = f' aria-label="{attrs_label}"' if False else ""
    return (f'<button type="button" class="btn {classes}{seul}" {attrs}>{ic(icone) if icone else ""}'
            f'{f"<span>{texte}</span>" if texte else ""}{ic(fin) if fin else ""}</button>')


def liste(valeur, classes="btn--secondary btn--sm", attrs=""):
    """La liste déroulante de SCRIBB : un bouton qui ouvre un menu, jamais un <select> natif."""
    return (f'<button type="button" class="btn {classes}" aria-haspopup="menu" aria-expanded="false" {attrs}>'
            f'<span>{valeur}</span>{ic("chevronDown")}</button>')


def interrupteur(allume=True, nom=""):
    o = "true" if allume else "false"
    return (f'<button type="button" class="strada-switch" role="switch" aria-checked="{o}" aria-label="{nom}">'
            f'<span class="strada-switch-track" data-on="{o}"><span class="strada-switch-knob"></span></span></button>')


def choix(texte, coche=False, case=True, nom="c"):
    t = "checkbox" if case else "radio"
    boite = " choice__input--box" if case else ""
    marque = ('<span class="choice__mark">' + '<svg class="ic" style="--v-icon:.625rem;stroke-width:3" aria-hidden="true"><use href="#i-check"/></svg></span>'
              if case else '<span class="choice__mark choice__mark--dot"></span>')
    return (f'<label class="choice"><span class="choice__control"><input class="choice__input{boite}" type="{t}" name="{nom}" '
            f'{"checked" if coche else ""}>{marque}</span><span>{texte}</span></label>')


def onglets(noms, ouvert=0, classes="", icones=None, comptes=None):
    s = f'<div class="ev-onglets {classes}" role="tablist">'
    for i, n in enumerate(noms):
        s += (f'<button type="button" role="tab" class="menu-item menu-item--bar" aria-selected="{"true" if i == ouvert else "false"}">'
              f'{ic(icones[i]) if icones else ""}<span>{n}</span>{f"<span class=ev-compte>{comptes[i]}</span>" if comptes and comptes[i] else ""}</button>')
    return s + "</div>"


def accordeon(titre, etat, icone, ouvert=False, corps="", allume=False):
    o = "true" if ouvert else "false"
    return (f'<div class="acc"><div class="acc-bar"><button type="button" class="acc-head" aria-expanded="{o}">'
            f'<span class="led" {"data-on=true" if allume else ""}></span><span class="ev-acc-icone">{ic(icone)}</span>'
            f'<span class="acc-title">{titre}</span><span class="acc-status">{etat}</span>'
            f'<svg class="acc-chev" aria-hidden="true"><use href="#i-chevronRight"/></svg></button></div>'
            f'<div class="acc-fold" {"" if ouvert else "hidden"}><div><div class="acc-body">{corps}</div></div></div></div>')


def champ(valeur="", indice="", icone=None, classes="", type_="text", suite=""):
    return (f'<div class="ev-champ {classes}">{ic(icone) if icone else ""}<input type="{type_}" value="{valeur}" placeholder="{indice}">{suite}</div>')


def rang(etiquette, contenu, aide=""):
    return (f'<div class="ev-rang"><label class="ev-etiquette">{etiquette}</label>{contenu}'
            f'{f"<p class=ev-aide>{aide}</p>" if aide else ""}</div>')


def ligne(titre, aide, allume=True):
    return (f'<div class="ev-rang"><div class="ev-ligne"><div><span class="ev-etiquette" style="margin:0">{titre}</span>'
            f'{f"<p class=ev-aide style=margin:0>{aide}</p>" if aide else ""}</div>{interrupteur(allume, titre)}</div></div>')


LOGO = f'<span class="ev-logo"><span class="ev-logo-marque">{ic("play")}</span>EDIVID</span>'
THEME = btn(icone="moon", classes="btn--ghost", attrs='data-action="clair" aria-label="Clair ou sombre"')

# ────────────────────────────────────────────────────────────────── écran : connexion
connexion = f'''
<section class="mq-ecran" data-vue="connexion"><div class="ev-connexion">
  <div class="ev-plaque ev-carte">
    {LOGO}
    <div><h1>Bienvenue</h1>
    <p class="muet">EDIVID monte vos vidéos face caméra : vous déposez vos rushs, le LLM propose un montage rythmé, vous l’ajustez en discutant.</p></div>
    {rang("Code d’accès", champ(indice="XXXX-XXXX", classes="ev-champ--lg ev-code"))}
    <button type="button" class="btn btn--primary btn--xl btn--pill" style="--v-width:100%">Entrer</button>
    <p class="ev-aide" style="margin:0">Les appareils du tailnet entrent sans code par l’adresse en https. Sinon, le code vous a été donné par la personne qui gère cet ordinateur ; il n’est demandé qu’une fois par navigateur.</p>
  </div></div>
</section>'''

# ────────────────────────────────────────────────────────────────── écran : accueil
def projet(titre, date, pastilles, icone="film"):
    return (f'<button type="button" class="btn btn--secondary btn--card ev-projet" data-action="ecran:projet"><span class="ev-affiche">{ic(icone)}</span>'
            f'<h3>{titre}</h3><span class="ev-meta">Créé le {date}</span><span class="ev-meta">{pastilles}</span></button>')

etapes = [("Déposez vos rushs", "Une vidéo entière ou plusieurs prises, directement depuis l’iPhone (HEVC, HDR acceptés)."),
          ("EDIVID les analyse", "Transcription mot à mot, repérage du visage et des silences."),
          ("Le LLM monte", "Il coupe, choisit les zooms et le style de coupe, puis relit son propre montage."),
          ("Vous ajustez", "En discutant avec lui ou d’un clic, puis vous exportez la vidéo finale.")]
accueil = f'''
<section class="mq-ecran" data-vue="accueil"><div class="ev-page">
  <header class="ev-page-tete">{LOGO}<span class="espace"></span>
    {btn("Paramètres", "settings", "btn--ghost", 'data-action="ecran:parametres"')}{THEME}</header>
  <div class="ev-titre"><div><h1>Vos projets</h1><p class="muet">Un projet = une vidéo à monter.</p></div><span class="espace"></span>
    {btn("Importer une sauvegarde", "upload", "btn--secondary btn--lg btn--pill")}
    {btn("Nouveau projet", "plus", "btn--primary btn--lg btn--pill")}</div>
  <div class="ev-etapes">{"".join(f'<div class="ev-etape"><span class="ev-num">{i + 1}</span><b>{t}</b><span>{d}</span></div>' for i, (t, d) in enumerate(etapes))}</div>
  <div class="ev-projets">
    {projet("Entraînement court et complet avec une chaise. Niveau facile.", "22/11/2026", '<span class="ev-pastille">3 rushs</span><span class="ev-pastille ev-pastille--rose">Monté</span><span class="ev-pastille ev-pastille--alerte">Aperçu à refaire</span>')}
    {projet("Épisode 0", "24/10/2026", '<span class="ev-pastille">1 rush</span><span class="ev-pastille ev-pastille--rose">Monté</span><span class="ev-pastille ev-pastille--ok">Rendu prêt</span>')}
    <button type="button" class="btn btn--dashed btn--card ev-projet" style="--v-justify:center;--v-items:center;--v-align:center;--v-min-h:12rem">{ic("plus")}<span>Nouveau projet</span></button>
  </div>
</div></section>'''

# ────────────────────────────────────────────────────────────────── écran : projet
def rush(nom, meta, haut=True, bas=True):
    return (f'<div class="ev-rush"><span class="ev-vignette">{ic("film")}</span><div style="flex:1;min-width:0"><div class="ev-rush-nom">{nom}</div>'
            f'<div class="ev-rush-meta"><span class="ev-pastille ev-pastille--ok">Prêt</span>{meta}</div></div><span class="ev-gestes">'
            f'{btn(icone="sliders", classes="btn--ghost", attrs="aria-label=Régler")}'
            f'{btn(icone="arrowUp", classes="btn--ghost", attrs="aria-label=Monter" + ("" if haut else " disabled"))}'
            f'{btn(icone="arrowDown", classes="btn--ghost", attrs="aria-label=Descendre" + ("" if bas else " disabled"))}'
            f'{btn(icone="trash", classes="btn--ghost-danger", attrs="aria-label=Supprimer")}</span></div>')

random.seed(7)
def barre(n, poids, tete=None):
    s = '<div class="ev-tl-barre">'
    styles = random.choices(list(poids), weights=list(poids.values()), k=n)
    for i, st in enumerate(styles):
        if tete is not None and i == tete:
            s += '<span class="ev-tete"></span>'
        s += f'<i class="s-{st}" style="flex:{random.randint(2, 14)}"></i>'
    return s + "</div>"

def tl(titre, detail, contenu):
    return f'<div class="ev-tl"><div class="ev-tl-titre"><b>{titre}</b><span>{detail}</span></div>{contenu}</div>'

def phrase(t, html, style="respiration", meta="Plan large", choisie=False, coupee=False):
    noms = {"respiration": "Respiration", "rafale": "Rafale", "impact": "Impact", "coupe": "Coupée"}
    return (f'<div class="ev-phrase s-{style}{" ev-phrase--coupee" if coupee else ""}" role="option" aria-selected="{"true" if choisie else "false"}">'
            f'<span class="led" data-on="true"></span><time>{t}</time><p>{html}</p>'
            f'{btn(icone="more", classes="btn--ghost btn--sm", attrs="aria-label=Actions")}'
            f'<div class="ev-meta"><b>{noms[style]}</b><span>· {meta}</span></div></div>')

F = lambda m: f'<span class="m-fort">{m}</span>'
R = lambda m: f'<span class="m-retire">{m}</span>'
T = lambda m: f'<span class="m-trouve">{m}</span>'

barre_texte = f'''
<div class="editor-toolbar ev-barre" role="toolbar" aria-label="Outils du texte">
  <div class="ev-barre-rang">
    <span class="editor-toolbar-group" role="group" aria-label="Lecture">
      {btn(icone="play", classes="btn--ghost", attrs='aria-label="Lire la phrase"')}<span class="ev-temps">1:12</span>
      {btn(icone="target", classes="btn--ghost", attrs='aria-label="Suivre la lecture" aria-pressed="true"')}</span>
    <span class="editor-toolbar-group" role="group" aria-label="Texte">
      {btn("Éditer", "edit", "btn--primary", 'data-action="ecran:editeur"')}</span>
    <span class="editor-toolbar-group" role="group" aria-label="Découpe">
      {btn("Cut ici", "scissors", "btn--ghost ev-court", 'title="Couper la phrase ici"')}{btn("Souder", "link", "btn--ghost ev-court", 'title="Souder à la phrase suivante"')}{btn("Séparer", "split", "btn--ghost ev-court", 'title="Séparer"')}{btn("Retirer", "none", "btn--ghost ev-court", 'title="Retirer du montage"')}</span>
    <span class="editor-toolbar-group" role="group" aria-label="Repères">
      {btn("Accroche", "star", "btn--ghost ev-court", 'title="Phrase d’accroche"')}{btn("Partie", "bookmark", "btn--ghost ev-court", 'title="Commencer une partie"')}{btn("Incruster", "sparkles", "btn--ghost ev-court", 'title="Incruster un média"')}</span>
  </div>
  <div class="ev-barre-rang">
    <button type="button" class="btn btn--secondary btn--sm" aria-pressed="true" title="Désélectionner"><span>1 phrase choisie</span>{ic("x")}</button>
    <span class="ev-reglage">Style de coupe {liste("Respiration", attrs='data-menu="style"')}</span>
    <span class="ev-reglage">Cadre {liste("Plan large")}</span>
    <span class="ev-reglage">Mouvement {liste("Selon le style de coupe")}</span>
    <span class="ev-reglage">Transition {liste("Entrée auto : flash blanc")}</span>
  </div>
</div>'''

texte = f'''
<section class="ev-plaque">
  <div class="ev-plaque-tete"><span class="ev-num">3</span><h2>Le texte de la vidéo</h2><span class="espace"></span>
    {onglets(["Toutes", "Gardées", "Coupées (2)"])}
    {btn(icone="maximize", classes="btn--ghost", attrs='aria-label="Agrandir le texte"')}{btn(icone="chevronUp", classes="btn--ghost", attrs='aria-label="Replier"')}</div>
  <div class="ev-plaque-corps">
    {barre_texte}
    <div class="ev-recherche">
      {champ("chaise", "Chercher dans le texte…", "search", suite='<small>2 / 7</small>' + btn(icone="chevronUp", classes="btn--ghost btn--sm", attrs='aria-label="Précédent"') + btn(icone="chevronDown", classes="btn--ghost btn--sm", attrs='aria-label="Suivant"') + btn(icone="x", classes="btn--ghost btn--sm", attrs='aria-label="Effacer"'))}
      {btn("Remplacer partout…", "edit", "btn--ghost")}
    </div>
    <div class="ev-phrases" role="listbox" aria-label="Phrases">
      {phrase("0:00", f"Tu n’as plus {F('d’excuse')} : c’est juste une question d’organisation et de {F('discipline')}.", "impact", "Gros plan · accroche")}
      {phrase("0:39", f"Bienvenue sur ma chaîne, pour être {F('heureux')} et en forme après cinquante ans.", "respiration", "Plan large")}
      {phrase("0:53", f"Aujourd’hui, c’est une vidéo {F('pratique')} : on va bouger et travailler tout le corps en vingt minutes.", "respiration", "Plan large · soudée")}
      {phrase("1:02", f"Tu as juste besoin de ta {F('motivation')}, de ta bonne humeur et d’une {T('chaise')}. C’est parti, suis-moi.", "respiration", "Plan large · entrée : glissé flou")}
      <div class="ev-partie"><span class="caps">Partie</span>{champ("Échauffement assis", classes="ev-champ--nu")}{btn(icone="trash", classes="btn--ghost-danger btn--sm", attrs='aria-label="Retirer la partie"')}</div>
      {phrase("1:12", f"On commence avec quelques exercices faciles pour <span class='m-lu'>s’échauffer</span>, assis sur la {T('chaise')}.", "respiration", "Plan large · entrée : flash blanc", choisie=True)}
      {phrase("1:19", "Inspire, lève les bras et, en expirant, on penche en avant.", "respiration", "Plan large")}
      {phrase("1:31", f"{R('Un, deux, trois, quatre,')} encore {R('cinq, six, sept, huit.')}", "rafale", "Plan serré · soudée · compte retiré")}
      {phrase("1:58", "Euh, attends, je reprends la position.", "coupe", "Retirée du montage", coupee=True)}
      {phrase("2:01", f"Essaie d’expirer en tournant, {F('doucement')}, sans forcer sur le dos.", "respiration", "Plan large")}
    </div>
  </div>
</section>'''

apercu = f'''
<section class="ev-plaque">
  <div class="ev-plaque-tete"><span class="ev-num">2</span><h2>Aperçu du montage</h2><span class="espace"></span>
    {onglets(["Origine", "Aperçu", "Vidéo finale"], 1)}{btn(icone="chevronUp", classes="btn--ghost", attrs='aria-label="Replier"')}</div>
  <div class="ev-plaque-corps">
    <div class="ev-lecteur">
      <div class="ev-mire">image de la vidéo</div>
      <span class="ev-plein">{btn(icone="maximize", classes="btn--secondary", attrs='aria-label="Plein écran"')}</span>
      <div class="ev-soustitre">quelques exercices faciles pour <mark>s’échauffer</mark></div>
      <div class="ev-transport">{ic("pause")}<span>1:14 / 23:40</span><span class="ev-piste"><i></i></span>{ic("volume")}</div>
    </div>
    <div class="ev-outils">
      {btn("Commenter ce moment", "comment", "btn--secondary")}{btn("Ce plan en qualité finale", "zoom", "btn--ghost")}{btn("Plein écran", "maximize", "btn--ghost")}
      <span class="espace"></span><span class="ev-reglage">Vitesse {liste("× 1,5")}</span>
    </div>
    <div class="ev-bascules">{choix("Timeline d’origine", True)}{choix("Timeline du montage", True)}{choix("PostProd en direct", True)}{choix("Son en direct", True)}</div>
    {tl("Montage", "23:40 · 124 plans · dernier aperçu", barre(64, {"respiration": 70, "rafale": 8, "impact": 4, "incrust": 3}, tete=4))}
    {tl("Origine — IMG_8867.MOV", "1:18 filmées · 1:09 gardées par le script", barre(9, {"respiration": 30, "impact": 30, "coupe": 20}))}
    {tl("Origine — IMG_8868.MOV", "22:14 filmées · 22:00 gardées par le script", barre(46, {"respiration": 80, "rafale": 8, "coupe": 6}))}
    {tl("Origine — IMG_8874.MOV", "0:34 filmées · 0:31 gardées par le script", barre(5, {"respiration": 60, "coupe": 20}))}
    <div class="ev-legende"><span class="s-impact"><i></i>Impact</span><span class="s-rafale"><i></i>Rafale</span><span class="s-respiration"><i></i>Respiration</span><span class="s-coupe"><i></i>Coupé</span><span class="s-incrust"><i></i>Incrustation</span></div>
    <div class="ev-stats"><div class="ev-stat"><b>23:40</b><span>sur 24:06 de rushs</span></div><div class="ev-stat"><b>124</b><span>plans</span></div><div class="ev-stat"><b>11,5 s</b><span>par plan en moyenne</span></div><div class="ev-stat"><b>4</b><span>zooms animés et transitions</span></div></div>
    <p class="ev-aide" style="display:flex;gap:.5rem;align-items:center">{ic("wave")}Son de cette vidéo — bruit : légère · écho : non · voix : clair et présent</p>
  </div>
</section>'''

rushs = f'''
<section class="ev-plaque">
  <div class="ev-plaque-tete"><span class="ev-num">1</span><h2>Vos rushs</h2><span class="espace"></span>
    <span class="ev-reglage">Montés dans cet ordre {liste("Trier…")}</span>{btn(icone="chevronUp", classes="btn--ghost", attrs='aria-label="Replier"')}</div>
  <div class="ev-plaque-corps">
    <button type="button" class="btn btn--dashed ev-depot">{ic("upload")}<strong>Glissez vos vidéos ici</strong><small>ou cliquez pour les choisir — MOV, MP4, HEVC, HDR</small></button>
    <div style="margin-top:.625rem">{btn("Choisir sur Google Drive", "cloud", "btn--secondary")}</div>
    <div class="ev-rushs">
      {rush("IMG_8867.MOV", "1:18 · 3840×2160 · HDR HLG converti", haut=False)}
      {rush("IMG_8868.MOV", "22:14 · 3840×2160 · HDR HLG converti")}
      {rush("IMG_8874.MOV", "0:34 · 3840×2160 · HDR HLG converti", bas=False)}
    </div>
  </div>
</section>'''

sous_titres = (ligne("Afficher les sous-titres", "Incrustés dans la vidéo finale.") +
               rang("Style", liste("Dynamique — mot à mot", "btn--secondary", 'style="--v-width:100%;--v-justify:space-between"')) +
               rang("Position", '<div role="radiogroup">' + choix("En bas", True, False, "pos") + choix("Au centre", False, False, "pos") + choix("En haut", False, False, "pos") + '</div>') +
               ligne("Mots forts en couleur", "", True) + ligne("Retirer les nombres comptés", "« Un, deux, trois… » ne s’affichent pas.", True))
panneau = f'''
<aside class="ev-plaque ev-panneau">
  {onglets(["Réglages", "Médias", "Textes", "PostProd"], 0, "ev-onglets--plein ev-onglets--haut", ["sliders", "image", "type", "sparkles"], [0, 1, 0, 0])}
  <div class="ev-note">{ic("info")}<span>Ouvrez un bloc pour régler. Chaque changement est enregistré aussitôt ; cliquez ensuite sur « Mettre à jour l’aperçu ».</span></div>
  {accordeon("Fiche de la vidéo", "Titre, description", "video")}
  {accordeon("Jeux de réglages", "Par défaut", "bookmark")}
  {accordeon("Vos consignes au monteur", "Aucune", "document")}
  {accordeon("Rythme et coupes", "Posé · silences gardés", "scissors", allume=True)}
  {accordeon("Sous-titres", "Dynamique · en bas", "type", True, sous_titres, True)}
  {accordeon("Cadrage et format", "Comme la source", "crop")}
  {accordeon("Son", "Voix claire", "wave", allume=True)}
  {accordeon("Générique de fin", "9 s", "film", allume=True)}
  {accordeon("Fichiers du projet", "1 Mo", "folder")}
</aside>'''

dock = f'''
<div class="ev-dock">
  <div class="ev-dock-tete">{ic("comment")}<b style="font-family:var(--font-round)">Assistant</b><span class="espace"></span>
    {btn(icone="chevronDown", classes="btn--ghost btn--sm", attrs='data-action="dock" aria-label="Replier l’assistant"')}</div>
  <div class="ev-fil">
    <div class="ev-bulle">Le montage est prêt. Dites-moi ce que vous voulez changer, avec vos mots : le rythme, les zooms, une phrase à couper… Je modifie, et un nouvel aperçu se prépare tout seul.</div>
    <div class="ev-bulle ev-bulle--moi">Moins de zooms pendant l’échauffement, et garde les silences.</div>
  </div>
  <div class="ev-suggestions">{"".join(btn(t, classes="btn--secondary btn--sm btn--pill") for t in ["Rends le montage plus nerveux", "Moins de zooms, plus sobre", "Plus d’émotion dans le récit du début", "Une secousse comique sur une phrase drôle"])}</div>
  <div class="ev-saisie">{btn(icone="document", classes="btn--ghost", attrs='aria-label="Consignes"')}{champ(indice="Demandez un changement…", classes="ev-champ--lg")}{btn(icone="star", classes="btn--ghost", attrs='aria-label="Demandes favorites"')}{btn(icone="send", classes="btn--primary btn--lg", attrs='aria-label="Envoyer"')}</div>
  <div class="ev-actions"><span class="ev-etat"><i></i>Des changements attendent un nouvel aperçu</span><span class="espace"></span>
    {btn("Refaire le montage", "sparkles", "btn--secondary btn--lg")}{btn("Mettre à jour l’aperçu", "rewrite", "btn--primary btn--lg", 'data-attention="true"')}
    {btn("Fabriquer la vidéo finale", "film", "btn--secondary btn--lg")}{btn("Exporter", "upload", "btn--secondary btn--lg", "disabled")}</div>
</div>'''

def pas(nom, fait=True, n=1):
    if fait:
        return f'<button type="button" class="btn btn--secondary"><span class="ev-rond">{ic("check")}</span><span>{nom}</span></button>'
    return f'<button type="button" class="btn btn--secondary" aria-current="step"><span class="ev-rond">{n}</span><span>{nom}</span></button>'

mots_editeur = [("On", ""), ("commence", ""), ("avec", ""), ("quelques", ""), ("exercices", "sel"), ("faciles", "sel"), ("pour", ""), ("s’échauffer,", "fort"),
                ("euh,", "retire"), ("assis", ""), ("sur", ""), ("la", ""), ("chaise.", "")]
def mot(m, e):
    c = {"fort": " m-fort", "retire": " m-retire"}.get(e, "")
    return f'<span class="ev-mot{c}" aria-selected="{"true" if e == "sel" else "false"}">{m}</span>'

editeur = f'''
<div class="ev-voile" data-action="ecran:projet"><div class="ev-fenetre" role="dialog" aria-label="Éditer la phrase" onclick="event.stopPropagation()">
  <div class="ev-fenetre-tete"><h2>Éditer la phrase</h2><span class="ev-pastille ev-pastille--etat">1:12 → 1:19</span><span class="ev-pastille">Échauffement assis</span><span class="espace"></span>
    {btn(icone="arrowLeft", classes="btn--ghost", attrs='aria-label="Phrase précédente"')}{btn(icone="arrowRight", classes="btn--ghost", attrs='aria-label="Phrase suivante"')}{btn(icone="x", classes="btn--ghost", attrs='data-action="ecran:projet" aria-label="Fermer"')}</div>
  <div class="ev-fenetre-corps">
    <div class="editor-toolbar ev-barre" role="toolbar" aria-label="Outils de la phrase"><div class="ev-barre-rang">
      <span class="editor-toolbar-group" role="group" aria-label="Écoute">{btn("Écouter", "play", "btn--ghost")}{btn("La sélection", "wave", "btn--ghost")}</span>
      <span class="editor-toolbar-group" role="group" aria-label="Sous-titres">
        {btn("Afficher", "check", "btn--ghost", 'aria-pressed="true"')}{btn("Barrer", "none", "btn--ghost", 'aria-pressed="false"')}{btn("Emphase", "star", "btn--ghost", 'aria-pressed="false"')}</span>
      <span class="editor-toolbar-group" role="group" aria-label="Phrase">{btn("Couper avant ce mot", "scissors", "btn--ghost")}{btn("Corriger le texte", "edit", "btn--ghost")}</span>
    </div></div>
    <div class="ev-mots" role="listbox" aria-label="Mots de la phrase">{"".join(mot(m, e) for m, e in mots_editeur)}</div>
    <div class="ev-raccourcis"><span><kbd>G</kbd> afficher</span><span><kbd>S</kbd> barrer</span><span><kbd>E</kbd> emphase</span><span><kbd>Espace</kbd> écouter</span><span><kbd>Maj</kbd> + clic : étendre la sélection</span><span class="espace"></span><span class="ev-pastille ev-pastille--etat">2 mots choisis</span></div>
    <div class="ev-reglages-grille">
      {rang("Style de coupe", liste("Respiration", "btn--secondary", 'data-menu="style"'))}{rang("Cadre", liste("Plan large", "btn--secondary"))}
      {rang("Mouvement", liste("Selon le style", "btn--secondary"))}{rang("Transition d’entrée", liste("Flash blanc", "btn--secondary"))}
    </div>
  </div>
  <div class="ev-fenetre-pied">{btn("Retirer la phrase du montage", "none", "btn--ghost-danger")}<span class="espace"></span>
    {btn("Annuler", classes="btn--ghost btn--lg", attrs='data-action="ecran:projet"')}{btn("Terminé", "check", "btn--primary btn--lg", 'data-action="ecran:projet"')}</div>
</div></div>'''

menu_style = f'''
<div class="menu ev-menu-pose" role="menu" id="menu-style" hidden>
  <div class="menu-label">Style de coupe</div>
  {"".join(f'<button type="button" role="menuitemradio" class="menu-item" aria-checked="{"true" if i == 0 else "false"}"><span class="menu-check">{ic("check")}</span><span class="menu-text">{n}</span></button>' for i, n in enumerate(["Respiration — on laisse le temps", "Rafale — coupes serrées", "Impact — gros plan, arrêt net"]))}
  <div class="menu-sep"></div>
  <button type="button" role="menuitem" class="menu-item"><span class="menu-check"></span><span class="menu-text">Revenir au réglage du projet</span></button>
</div>'''

projet_ecran = f'''
<section class="mq-ecran" data-vue="projet">
  <header class="ev-haut">{btn(icone="arrowLeft", classes="btn--ghost", attrs='data-action="ecran:accueil" aria-label="Retour aux projets"')}{LOGO}
    {champ("Entraînement court et complet avec une chaise", classes="ev-champ--nu ev-nom")}<span class="espace"></span>
    {btn("Guide", "help", "btn--ghost")}{btn(icone="settings", classes="btn--ghost", attrs='data-action="ecran:parametres" aria-label="Paramètres"')}{THEME}{btn(icone="trash", classes="btn--ghost-danger", attrs='aria-label="Supprimer le projet"')}</header>
  <nav class="ev-parcours" aria-label="Parcours">{'<span class="ev-trait"></span>'.join([pas("Rushs"), pas("Analyse"), pas("Montage"), pas("Ajustements"), pas("Export", False, 5)])}</nav>
  <main class="ev-grille"><div class="ev-colonne">{rushs}<div class="ev-atelier">{apercu}{texte}</div></div>{panneau}</main>
  {dock}{editeur}{menu_style}
</section>'''

# ────────────────────────────────────────────────────────────────── écran : paramètres
parametres = f'''
<section class="mq-ecran" data-vue="parametres"><div class="ev-page ev-page--etroite">
  <header class="ev-page-tete">{btn(icone="arrowLeft", classes="btn--ghost", attrs='data-action="ecran:accueil" aria-label="Retour"')}{LOGO}<span class="espace"></span>{THEME}</header>
  <div class="ev-titre"><div><h1>Paramètres</h1><p class="muet">Communs à tous les projets et à toutes les personnes qui utilisent EDIVID sur cet ordinateur.</p></div></div>

  <section class="ev-plaque ev-section"><h2>{ic("user")}Votre compte Google</h2>
    <p>Filmez à l’iPhone et déposez la vidéo dans votre Google Drive : EDIVID la monte tout seul, la vidéo finale y revient, et vous publiez sur YouTube depuis « Exporter ».</p>
    <div class="ev-note" style="margin-bottom:.875rem">{ic("info")}<span>Pas encore disponible ici : la connexion avec Google s’active une seule fois, par la personne qui gère EDIVID (une quinzaine de minutes, sans rien installer).</span></div>
    {btn("Activer la connexion Google", "settings", "btn--primary btn--lg")}</section>

  <section class="ev-plaque ev-section"><h2>{ic("mail")}Prévenir par courriel</h2>
    <p>Un message quand un montage est prêt, quand la vidéo finale est prête, ou si quelque chose échoue.</p>
    {ligne("Envoyer des courriels", "", False)}
    {rang("Destinataires", champ(indice="vous@exemple.fr, collegue@exemple.fr"), "Une ou plusieurs adresses, séparées par des virgules.")}
    {ligne("Montage prêt", "Après le premier aperçu d’un montage par le LLM.")}
    {ligne("Vidéo finale prête", "Une fois la vidéo finale fabriquée.")}
    {ligne("Problème", "Si une analyse, un montage ou un rendu échoue.")}
    <div style="margin-top:.875rem">{accordeon("Serveur d’envoi", "SSL · port 465", "plug", True,
        rang("Serveur", champ(indice="mail.exemple.fr")) + rang("Sécurité", onglets(["SSL (465)", "STARTTLS (587)", "Aucune"], 0, "ev-onglets--plein")) +
        '<div class="ev-deux" style="margin-top:.875rem">' + rang("Identifiant", champ()) + rang("Mot de passe", champ(type_="password", valeur="motdepasse")) + '</div>' +
        rang("Expéditeur", champ("EDIVID &lt;hello@karayan.tech&gt;"), "Tel qu’il apparaît dans la boîte de réception."))}</div>
    <div class="ev-ligne" style="margin-top:1rem;justify-content:flex-start">{btn("Enregistrer", classes="btn--primary btn--lg")}{btn("Envoyer un essai", "mail", "btn--secondary btn--lg")}</div></section>

  <section class="ev-plaque ev-section"><h2>{ic("cloud")}Google Drive : monter depuis l’iPhone</h2>
    <p>Déposez une vidéo dans un dossier du Drive : EDIVID la récupère, la monte, la rend, dépose la vidéo finale dans un autre dossier et vous prévient.</p>
    <div class="ev-pas"><span class="ev-num">1</span><b>Relier son compte Google</b><span>Une fois par compte, dans la carte ci-dessus.</span></div>
    <div class="ev-pas"><span class="ev-num">2</span><b>Envoyer depuis l’iPhone</b><span>App Google Drive → dossier « EDIVID/À monter » → Importer.</span></div>
    <div class="ev-pas"><span class="ev-num">3</span><b>Récupérer la vidéo finale</b><span>Elle arrive dans « EDIVID/Montages ».</span></div>
    <div class="ev-deux" style="margin-bottom:.875rem">{rang("Dossier d’entrée", champ("EDIVID/À monter", icone="folder"))}{rang("Dossier de sortie", champ("EDIVID/Montages", icone="folder"))}</div>
    {rang("Fréquence", liste("2 minutes", "btn--secondary", 'style="--v-width:100%;--v-justify:space-between"'))}
    {ligne("Fabriquer la vidéo finale tout seul", "Sinon, EDIVID s’arrête à l’aperçu et vous prévient.")}
    {ligne("Déposer la vidéo finale sur le Drive", "")}
    <div class="ev-ligne" style="margin-top:1rem;justify-content:flex-start">{btn("Enregistrer", classes="btn--primary btn--lg")}{btn("Vérifier la liaison", classes="btn--secondary btn--lg")}{btn("Regarder maintenant", classes="btn--ghost btn--lg")}</div></section>

  <section class="ev-plaque ev-section"><h2>{ic("monitor")}Encodage matériel</h2>
    <p>Absent : EDIVID encode avec le processeur (plus lent, même qualité). Pour l’activer, installez le paquet du pilote puis redémarrez EDIVID :</p>
    <div class="ev-commande"><code>sudo apt install libnvidia-encode-595-server libnvidia-decode-595-server</code>{btn(icone="copy", classes="btn--ghost btn--sm", attrs='aria-label="Copier"')}</div>
    <div class="ev-commande"><code>systemctl --user restart edivid</code>{btn(icone="copy", classes="btn--ghost btn--sm", attrs='aria-label="Copier"')}</div></section>
</div></section>'''

# ────────────────────────────────────────────────────────────────── page
THEMES = [("", "Nuit (défaut)"), ("mer", "Mer"), ("foret", "Forêt"), ("bonbon", "Bonbon"), ("velour", "Velours"), ("jade", "Jade"), ("ocre", "Ocre"),
          ("automne", "Automne"), ("cendre", "Cendre"), ("computer", "Computer")]
ECRANS = [("connexion", "Connexion"), ("accueil", "Accueil"), ("projet", "Projet"), ("editeur", "Éditeur de phrase"), ("parametres", "Paramètres")]
feuilles = "".join(f'<link rel="stylesheet" href="css/{f}.css">' for f in
                   ["palette-global", "ambiances", "matiere-strada", "buttons", "menus", "accordions", "switch", "choices", "bubble-toolbar"])
page = f'''<!doctype html>
<html lang="fr">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>EDIVID — maquettes aux feuilles de SCRIBB</title>
{feuilles}<link rel="stylesheet" href="maquette.css"></head>
<body data-ecran="projet">
<svg style="display:none" xmlns="http://www.w3.org/2000/svg">{symboles}</svg>
<div class="mq-bandeau"><b>Maquettes EDIVID × SCRIBB</b>
  <span class="mq-groupe"><span class="mq-titre">Écran</span>{"".join(f'<button type="button" class="btn btn--on-primary btn--sm" data-action="ecran:{c}" data-ecran-bouton="{c}">{n}</button>' for c, n in ECRANS)}</span>
  <span class="mq-groupe"><span class="mq-titre">Thème</span>{"".join(f'<button type="button" class="btn btn--on-primary btn--sm" data-action="theme:{c}" data-theme-bouton="{c}">{n}</button>' for c, n in THEMES)}</span>
  <span class="mq-groupe"><button type="button" class="btn btn--on-primary btn--sm" data-action="clair">Clair / sombre</button></span>
</div>
{connexion}{accueil}{projet_ecran}{parametres}
<script src="maquette.js"></script>
</body></html>'''
(ICI / "index.html").write_text(page)
print("index.html :", len(page), "octets")
