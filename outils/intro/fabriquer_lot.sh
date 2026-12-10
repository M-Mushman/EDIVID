#!/usr/bin/env bash
# Intro animée pour toute une série de photos, sans surveillance (systemd-run ; reprend là où il s'est arrêté).
# Usage : outils/intro/fabriquer_lot.sh [dossier_d_essai=essais/2026-10-27-intro]
#   EDIVID_GRAINES="31 32"            tirages Wan par format (défaut : 31 32)
#   EDIVID_JINGLES=<dossier>          jingles (défaut : <dossier_d_essai>/jingles ; l'essai d'octobre les a tous)
# Le dossier d'essai contient photos.json (fiches : tenue, pose, regard, fond, mouvement) et sources/<nom>.jpg
# plus sources/logo_by_edina.png.
# Attend la fin du service edivid-intro (même carte), puis :
# 1. décor prolongé par FLUX.2 klein pour chaque photo (un seul bail) ;
# 2. photo par photo : N tirages Wan par format (un bail par photo, la carte est rendue entre deux photos),
#    le visage de la photo recollé sur chaque tirage (visage.py), puis les trois formats assemblés pour chaque
#    tirage, avec le jingle par défaut.
# Journal : <dossier>/lot.log ; résultats : <dossier>/RESULTATS_LOT.md et planches/.
set -uo pipefail
cd "$(dirname "$0")/../.."
I=${1:-essais/2026-10-27-intro}
PY=.venv-video/bin/python
export HF_HUB_OFFLINE=1 PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
GRAINES=${EDIVID_GRAINES:-"31 32"}
GRAINES_JSON="[$(echo $GRAINES | sed 's/ /, /g')]"
NB_GRAINES=$(echo $GRAINES | wc -w)
JINGLES=${EDIVID_JINGLES:-$I/jingles}
LOGO=$I/sources/logo_by_edina.png
L=$I/lot
# Le modèle résident d'azoth garde 11,5 Go : 13 064 Mo restent (état du contrôleur, 2026-12-10) ; Wan en prend 11.
VRAM=13000

echo "== début $(date -Is)"
# Baux laissés ouverts par un arrêt brutal précédent : rendus.
export EDIVID_BAUX=$I/baux_ouverts.txt
touch $EDIVID_BAUX
while read -r b; do
  [ -n "$b" ] && curl -s -X POST "${EDIVID_AZOTHD:-http://127.0.0.1:8016}/api/v1/admission/leases/$b/release" >/dev/null && echo "bail orphelin $b rendu"
done < $EDIVID_BAUX
: > $EDIVID_BAUX
while systemctl --user is-active -q edivid-intro; do sleep 60; done
echo "== edivid-intro terminé $(date -Is)"
mkdir -p $L

# 1. Décors.
outils/intro/sous_bail.sh $VRAM 3600 $PY outils/intro/etendre_flux.py $I/photos.json $I/sources $L 2>&1 \
  | grep --line-buffered -v -E 'it/s|s/it' || echo "!! décors en échec"

# Jingle par défaut, dans sa version intro (à remplacer après écoute : recomposer avec composer.py).
DEF=$(ls -d $JINGLES/A_pop_solaire/jingle_*/ 2>/dev/null | head -1); DEF=${DEF%/}

# 2. Animation puis assemblage, photo par photo.
for nom in $(python3 -c "import json;print(' '.join(json.load(open('$I/photos.json'))))"); do
  [ -s "$L/$nom/depart_horizontal.png" ] && [ -s "$L/$nom/depart_vertical.png" ] || { echo "!! $nom : pas de décor"; continue; }
  python3 - "$I/photos.json" "$nom" "$L" "$GRAINES_JSON" > "$L/$nom/travaux.json" <<'PYEOF'
import json, sys
fiches, nom, L, graines = json.load(open(sys.argv[1])), sys.argv[2], sys.argv[3], json.loads(sys.argv[4])
f = fiches[nom]
regard = {"camera": "She keeps looking straight into the camera lens with a warm, natural smile; her eyes stay on the camera.",
          "profile": "She keeps her face in profile with a gentle smile.",
          "main": "She keeps looking at her open hand with a gentle smile."}[f["regard"]]
decor = {"studio": "in front of a plain light grey studio backdrop", "rue": "in a quiet old Paris street",
         "port": "on the stone quay of a small Italian seaside harbour at golden hour, calm glittering water, small "
                 "moored boats and pastel houses on the hillside behind her"}[f["fond"]]
NEGATIF_CALME = None  # celle d'anime_wan.py
NEGATIF_SAUT = ("static image, frozen, distorted face, deformed eyes, cross-eyed, extra fingers, deformed hands, morphing, "
                "flicker, blurry, low quality, jpeg artifacts, text, watermark, subtitles, overexposed, cartoon, painting, "
                "turning around, walking, looking away, camera shake, camera movement, extra limbs, duplicate person, "
                "bending forward, bowing, crouching, hunched over, arms down, hair covering the face, head down, head turned")
mouvement = f.get("mouvement", "immobile")
if mouvement == "saut":
    # Saut sur place (demande du 2026-12-10) : caméra fixe, le visage reste tourné vers l'objectif, les cheveux volent.
    consigne = (f"Cinematic travel video, smooth natural motion. The camera is locked on a tripod: the framing stays exactly "
                f"the same and her whole figure stays in frame. "
                f"A joyful laughing woman with long blond hair, wearing {f['tenue']}, {f['pose']} {decor}. "
                f"{regard} She bends her knees slightly and makes a light, natural joyful jump straight up, both arms "
                f"stretched high above her head, her long blond hair flying up and floating, then lands softly on the "
                f"same spot and immediately stands upright again in her exact starting pose, both arms raised high in a "
                f"V, chest up, head up, smiling at the camera, and holds that pose, perfectly still, until the end. She "
                f"never bends forward, never lowers her arms; her face always stays visible, upright and turned to the "
                f"camera, sharp, identical and undistorted. Sharp focus, realistic skin, high detail.")
    # Premier essai (2026-12-10, v1) : « jumps straight up… lands softly… big happy smile » → saut énorme puis elle se
    # penchait en avant, bras bas, cheveux sur le visage, jusqu'à la fin (l'intro se fige sur la dernière image).
    negatif = NEGATIF_SAUT
else:
    # Caméra presque immobile : une avancée franche, sur une pose en pied, la sortait du cadre (essai du 2026-10-28).
    consigne = (f"Cinematic fashion photo shoot. The camera is almost static: an extremely slow, barely perceptible push-in, "
                f"the framing stays the same and her whole figure stays in frame. "
                f"A smiling woman with long blond hair, wearing {f['tenue']}, {f['pose']}, holds her pose perfectly still {decor}. "
                f"{regard} A gentle breeze softly lifts and floats strands of her long blond hair. Minimal body movement, only "
                f"natural breathing; no turning, no gestures. Professional lighting, sharp focus, realistic skin, high detail.")
    negatif = NEGATIF_CALME
print(json.dumps([{"image": f"{L}/{nom}/depart_{fmt}.png", "sortie": f"{L}/{nom}/anim_{fmt}.mp4", "consigne": consigne,
                   "negatif": negatif, "graines": graines} for fmt in ("horizontal", "vertical")], ensure_ascii=False))
PYEOF
  manque=0
  for g in $GRAINES; do for fmt in horizontal vertical; do [ -s "$L/$nom/anim_${fmt}_g$g.mp4" ] || manque=1; done; done
  if [ $manque = 1 ]; then
    echo "== $nom : animation $(date -Is)"
    outils/intro/sous_bail.sh $VRAM $((600 * 2 * NB_GRAINES)) $PY outils/intro/anime_wan.py --lot "$L/$nom/travaux.json" 2>&1 \
      | grep --line-buffered -E '"graine"|total_s|Error|bail' || echo "!! $nom : animation en échec"
  fi
  # Visage de la photo recollé sur chaque tirage (processeur seul) : Wan déforme les visages de petite taille.
  for g in $GRAINES; do for fmt in horizontal vertical; do
    a="$L/$nom/anim_${fmt}_g$g.mp4"; r="$L/$nom/visage_${fmt}_g$g.mp4"
    [ -s "$a" ] && ! [ "$r" -nt "$a" ] || continue
    nice $PY outils/intro/visage.py "$a" "$I/sources/$nom.jpg" "$r" 2>&1 | grep -v -E 'WARN|setPreferable' \
      || echo "!! $nom $fmt g$g : visage en échec"
  done; done
  [ -n "$DEF" ] || continue
  for g in $GRAINES; do
    h="$L/$nom/visage_horizontal_g$g.mp4"; v="$L/$nom/visage_vertical_g$g.mp4"
    [ -s "$h" ] && [ -s "$v" ] || continue
    [ "$L/$nom/rendus_g$g/intro_1080x1920.mp4" -nt "$v" ] && [ "$L/$nom/rendus_g$g/intro_1080x1920.mp4" -nt "$h" ] && continue
    $PY outils/intro/composer.py "$h" "$v" "$DEF/intro.wav" $LOGO "$L/$nom/rendus_g$g" || echo "!! $nom g$g : assemblage en échec"
  done
  # Planche : 8 images de chaque tirage, pour choisir d'un coup d'œil (un saut se lit sur plus de 4 images).
  mkdir -p $I/planches
  for g in $GRAINES; do for fmt in horizontal vertical; do
    a="$L/$nom/visage_${fmt}_g$g.mp4"; [ -s "$a" ] || continue
    ffmpeg -v error -y -i "$a" -vf "select='not(mod(n\,13))',scale=-2:360,tile=8x1" -frames:v 1 \
      "$I/planches/${nom}_${fmt}_g$g.jpg"
  done; done
done

{
  echo "# Intro animée — série de photos ($(date '+%d/%m/%Y %H:%M'))"
  echo
  echo "Jingle par défaut : $DEF. Planches de choix : planches/<photo>_<format>_g<tirage>.jpg."
  echo
  for d in $L/*/; do
    nom=$(basename "$d")
    echo "## $nom"
    for f in "$d"rendus_g*/intro_*.mp4; do [ -e "$f" ] && echo "- ${f#$I/}"; done
  done
} > $I/RESULTATS_LOT.md
echo "== fin $(date -Is)"
