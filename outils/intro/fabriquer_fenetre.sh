#!/usr/bin/env bash
# Intro « saut » par fenêtre serrée (fenetre.py), sans surveillance (systemd-run ; reprend là où il s'est arrêté).
# Usage : outils/intro/fabriquer_fenetre.sh <dossier_d_essai> <nom_photo>   (EDIVID_GRAINES="41 42 43", EDIVID_JINGLES)
# Attend : <dossier>/fenetre/fenetre_depart.png + fenetre.json (fenetre.py preparer), <dossier>/lot/<nom>/etendue_*.png
# (etendre_flux.py), <dossier>/sources/<nom>.jpg et logo_by_edina.png.
# 1. Wan sur la fenêtre, N tirages (un bail) ; 2. visage de la photo recollé (couche « visage ») ; 3. composition
# sur la plaque de chaque format, couches « brut » et « visage » ; 4. six formats par (tirage, couche) ; 5. planches.
set -uo pipefail
cd "$(dirname "$0")/../.."
I=$1; NOM=$2
PY=.venv-video/bin/python
export HF_HUB_OFFLINE=1 PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True
GRAINES=${EDIVID_GRAINES:-"41 42 43"}
GRAINES_JSON="[$(echo $GRAINES | sed 's/ /, /g')]"
NB=$(echo $GRAINES | wc -w)
JINGLES=${EDIVID_JINGLES:-$I/jingles}
LOGO=$I/sources/logo_by_edina.png
F=$I/fenetre
L=$I/lot/$NOM
VRAM=13000
export EDIVID_BAUX=$I/baux_ouverts.txt
touch $EDIVID_BAUX
while read -r b; do
  [ -n "$b" ] && curl -s -X POST "${EDIVID_AZOTHD:-http://127.0.0.1:8016}/api/v1/admission/leases/$b/release" >/dev/null && echo "bail orphelin $b rendu"
done < $EDIVID_BAUX
: > $EDIVID_BAUX
echo "== début $(date -Is)"

# 1. Wan.
python3 - "$F" "$GRAINES_JSON" > $F/travaux.json <<'PYEOF'
import json, sys
F, graines = sys.argv[1], json.loads(sys.argv[2])
consigne = ("Cinematic travel video, smooth natural motion. The camera is locked on a tripod: the framing stays exactly the same "
            "and her whole figure stays in frame. A joyful laughing woman with long blond hair, wearing a short fitted red dress "
            "and black strappy high-heeled sandals, standing with both arms raised high in a joyful V, laughing, on the stone quay "
            "of a small Italian seaside harbour at golden hour, calm glittering water, small moored boats and pastel houses on the "
            "hillside behind her. She keeps looking straight into the camera lens with a warm, natural smile; her eyes stay on the "
            "camera. She bends her knees slightly and makes a light, natural joyful jump straight up, both arms stretched high above "
            "her head, her long blond hair bouncing and floating naturally with the jump, then lands softly on the same spot and "
            "immediately stands upright again in her exact starting pose, both arms raised high in a V, chest up, head up, smiling "
            "at the camera, and holds that pose, perfectly still, until the end. She never bends forward, never lowers her arms; "
            "her face always stays visible, upright and turned to the camera, sharp, identical and undistorted, her hair neat and "
            "natural. Sharp focus, realistic skin, detailed face and hair, high detail.")
negatif = ("static image, frozen, distorted face, deformed eyes, cross-eyed, extra fingers, deformed hands, morphing, flicker, "
           "blurry, low quality, jpeg artifacts, text, watermark, subtitles, overexposed, cartoon, painting, turning around, "
           "walking, looking away, camera shake, camera movement, extra limbs, duplicate person, bending forward, bowing, "
           "crouching, hunched over, arms down, hair covering the face, head down, head turned, messy hair, tangled hair")
print(json.dumps([{"image": f"{F}/fenetre_depart.png", "sortie": f"{F}/anim.mp4", "consigne": consigne, "negatif": negatif,
                   "graines": graines}], ensure_ascii=False))
PYEOF
manque=0; for g in $GRAINES; do [ -s $F/anim_g$g.mp4 ] || manque=1; done
if [ $manque = 1 ]; then
  echo "== animation $(date -Is)"
  outils/intro/sous_bail.sh $VRAM $((600 * NB)) $PY outils/intro/anime_wan.py --lot $F/travaux.json 2>&1 \
    | grep --line-buffered -E '"graine"|total_s|Error|bail' || echo "!! animation en échec"
fi

# 2. Visage recollé (processeur).
ECH=$(python3 -c "import json;print(json.load(open('$F/fenetre.json'))['echelle'])")
for g in $GRAINES; do
  a=$F/anim_g$g.mp4; v=$F/visage_g$g.mp4
  [ -s "$a" ] && ! [ "$v" -nt "$a" ] || continue
  nice $PY outils/intro/visage.py "$a" $I/sources/$NOM.jpg "$v" 1.6 $ECH 2>&1 | grep -v -E 'WARN|setPreferable' || echo "!! visage g$g en échec"
done

# 2 bis. Identité InsightFace (processeur, .venv-identite) : empreinte d'Edina sur les photos d'octobre + celle-ci, puis
# visage remplacé image par image (couche « identite »).
PYI=.venv-identite/bin/python
EMP=$F/empreinte_edina.npz
[ -s $EMP ] || $PYI outils/intro/identite.py empreinte $EMP essais/2026-10-27-intro/sources/paris*.jpg essais/2026-10-27-intro/sources/paris*.JPG $I/sources/$NOM.jpg 2>&1 | grep -E '^\{' | tail -1
for g in $GRAINES; do
  a=$F/anim_g$g.mp4; o=$F/identite_g$g.mp4
  [ -s "$a" ] && ! [ "$o" -nt "$a" ] || continue
  nice $PYI outils/intro/identite.py appliquer "$a" $EMP "$o" 2>&1 | grep -E '^\{' || echo "!! identité g$g en échec"
done

# 3. Composition sur les plaques. Position de la photo dans chaque plaque : mise en page d'etendre_flux.py (placer).
read -r PH PV <<< "$($PY - "$L" "$I/sources/$NOM.jpg" <<'PYEOF'
import sys; sys.path.insert(0, "outils/intro"); import etendre_flux as e
from PIL import Image
pw, ph = Image.open(sys.argv[2]).size
print(",".join(map(str, e.placer("horizontal", 2048, 1120, pw, ph))), ",".join(map(str, e.placer("vertical", 1120, 2032, pw, ph))))
PYEOF
)"
for g in $GRAINES; do for couche in brut visage identite; do
  src=$F/anim_g$g.mp4; [ $couche = brut ] || src=$F/${couche}_g$g.mp4
  [ -s "$src" ] || continue
  h=$F/${couche}_g${g}_horizontal.mp4; v=$F/${couche}_g${g}_vertical.mp4
  [ "$h" -nt "$src" ] || nice $PY outils/intro/fenetre.py composer $F/fenetre.json "$src" $L/etendue_horizontal.png "$PH" 3840 "$h" || echo "!! composition $couche g$g h"
  [ "$v" -nt "$src" ] || nice $PY outils/intro/fenetre.py composer $F/fenetre.json "$src" $L/etendue_vertical.png "$PV" 2160 "$v" || echo "!! composition $couche g$g v"
done; done

# 4. Six formats.
DEF=$(ls -d $JINGLES/A_pop_solaire/jingle_*/ 2>/dev/null | head -1); DEF=${DEF%/}
for g in $GRAINES; do for couche in brut visage identite; do
  h=$F/${couche}_g${g}_horizontal.mp4; v=$F/${couche}_g${g}_vertical.mp4
  [ -s "$h" ] && [ -s "$v" ] && [ -n "$DEF" ] || continue
  [ "$F/rendus_${couche}_g$g/intro_1080x1920.mp4" -nt "$v" ] && continue
  rm -rf $F/rendus_${couche}_g$g
  $PY outils/intro/composer.py "$h" "$v" "$DEF/intro.wav" $LOGO $F/rendus_${couche}_g$g 2>&1 | grep -v -E 'WARN|setPreferable' || echo "!! assemblage $couche g$g"
done; done

# 5. Planches : 8 images de chaque composition horizontale ; visage en gros plan, brut contre recollé.
mkdir -p $F/planches
for g in $GRAINES; do for couche in brut visage identite; do
  h=$F/${couche}_g${g}_horizontal.mp4; [ -s "$h" ] || continue
  ffmpeg -v error -y -i "$h" -vf "select='not(mod(n\,13))',scale=-2:360,tile=8x1" -frames:v 1 $F/planches/${couche}_g${g}_horizontal.jpg
done; done
$PY - "$F" "$GRAINES" <<'PYEOF' 2>&1 | grep -v -E 'WARN|setPreferable'
import sys, subprocess, numpy as np, cv2
F, graines = sys.argv[1], sys.argv[2].split()
d = cv2.FaceDetectorYN.create("modeles/yunet/face_detection_yunet_2023mar.onnx", "", (704, 1280), 0.5)
for g in graines:
    rangs = []
    for couche in ("anim", "visage", "identite"):
        f = f"{F}/{couche}_g{g}.mp4"
        if not __import__("os").path.exists(f):
            continue
        info = subprocess.run(["ffprobe","-v","error","-select_streams","v:0","-show_entries","stream=width,height","-of","csv=p=0",f],capture_output=True,text=True).stdout.strip().split(",")
        w, h = int(info[0]), int(info[1])
        b = subprocess.run(["ffmpeg","-v","error","-i",f,"-f","rawvideo","-pix_fmt","bgr24","-"],capture_output=True,check=True).stdout
        ims = np.frombuffer(b, np.uint8).reshape(-1, h, w, 3)
        det = cv2.FaceDetectorYN.create("modeles/yunet/face_detection_yunet_2023mar.onnx", "", (w, h), 0.5)
        tuiles = []
        for n in (0, 15, 25, 32, 40, 50, 65, 92):
            _, r = det.detect(np.ascontiguousarray(ims[n]))
            if r is None:
                tuiles.append(np.zeros((320, 240, 3), np.uint8)); continue
            x, y, l, t = [int(v) for v in r[np.argmax(r[:, 14])][:4]]
            cx, cy = x + l // 2, y + t // 2; demi = int(1.1 * t)
            x0, x1 = max(0, cx - int(0.75 * demi)), min(w, cx + int(0.75 * demi)); y0, y1 = max(0, cy - demi), min(h, cy + demi)
            tuiles.append(cv2.resize(ims[n][y0:y1, x0:x1], (240, 320), interpolation=cv2.INTER_LANCZOS4))
        rangs.append(np.concatenate(tuiles, axis=1))
    cv2.imwrite(f"{F}/planches/visages_g{g}.jpg", np.concatenate(rangs, axis=0), [cv2.IMWRITE_JPEG_QUALITY, 92])
PYEOF
{
  echo "# Intro « saut » par fenêtre serrée ($(date '+%d/%m/%Y %H:%M'))"; echo
  echo "Couches : brut = animation Wan telle quelle ; visage = visage de la photo recollé ; identite = visage remplacé par"
  echo "l'empreinte InsightFace d'Edina. Planches : fenetre/planches/ (visages_g<n>.jpg : brut / visage / identite)."; echo
  for d in $F/rendus_*/; do echo "## $(basename $d)"; for f in "$d"intro_*.mp4; do [ -e "$f" ] && echo "- ${f#$I/}"; done; done
} > $I/RESULTATS_FENETRE.md
echo "== fin $(date -Is)"
