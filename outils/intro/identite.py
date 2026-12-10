"""Identité du visage par InsightFace : empreinte moyenne sur plusieurs photos de la personne, puis remplacement du
visage image par image dans une animation (inswapper_128), dans la pose et l'expression produites par Wan.

Usage :
  python identite.py empreinte <sortie.npz> <photo…>
      Empreinte ArcFace (buffalo_l) de chaque photo (le visage le plus sûr), moyenne normalisée ; affiche l'accord
      de chaque photo avec la moyenne (une photo d'une autre personne ou un visage mal détecté ressort en dessous de 0,3
      et est écarté).
  python identite.py appliquer <anim.mp4> <empreinte.npz> <sortie.mp4> [texture=0.8]
      Sur chaque image : visages détectés, celui qui suit le visage de l'image précédente (le plus grand au départ),
      remplacé par l'empreinte ; l'image est écrite telle quelle quand aucun visage n'est trouvé. inswapper rend un
      visage doux (il travaille en 128 px) : les détails fins de l'image de Wan (grain, cils, mèches ; écart à un flou
      de 1,3 px) sont rendus à la zone remplacée, au coefficient `texture` (0 pour l'écarter). Essai du 2026-12-10 :
      nettement plus net, visage inchangé.

Environnement : .venv-identite (insightface 0.7.3, onnxruntime processeur) ; modèles dans modeles/insightface/
(buffalo_l et inswapper_128.onnx). Licence d'inswapper_128 : recherche non commerciale (InsightFace) ; l'usage dans une
vidéo publiée est une décision à part.
"""
import json
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np

RACINE = Path(__file__).resolve().parents[2] / "modeles/insightface"


def analyse(det_size=(640, 640)):
    from insightface.app import FaceAnalysis
    app = FaceAnalysis(name="buffalo_l", root=str(RACINE), providers=["CPUExecutionProvider"])
    app.prepare(ctx_id=-1, det_size=det_size)
    return app


def empreinte(sortie: Path, photos: list[Path]) -> None:
    app = analyse()
    embs, noms = [], []
    for p in photos:
        img = cv2.imread(str(p))
        if img is None:
            continue
        faces = app.get(img)
        if not faces:
            print(json.dumps({"photo": p.name, "visage": "aucun"}), flush=True)
            continue
        f = max(faces, key=lambda f: f.det_score * (f.bbox[2] - f.bbox[0]))
        embs.append(f.normed_embedding)
        noms.append(p.name)
    E = np.array(embs)
    moy = E.mean(axis=0)
    moy /= np.linalg.norm(moy)
    accord = E @ moy
    garde = accord >= 0.3
    for n, a, g in zip(noms, accord, garde):
        print(json.dumps({"photo": n, "accord": round(float(a), 3), "garde": bool(g)}), flush=True)
    moy = E[garde].mean(axis=0)
    moy /= np.linalg.norm(moy)
    np.savez(sortie, empreinte=moy.astype(np.float32), photos=np.array(noms)[garde])
    print(json.dumps({"empreinte": str(sortie), "photos_gardees": int(garde.sum()), "photos": len(noms),
                      "accord_moyen": round(float((E[garde] @ moy).mean()), 3)}), flush=True)


def texturer(brut: np.ndarray, remplace: np.ndarray, coef: float) -> np.ndarray:
    """Rend à la zone remplacée (là où les deux images diffèrent, élargie et fondue) les détails fins de l'image brute."""
    b, r = brut.astype(np.float32), remplace.astype(np.float32)
    diff = np.abs(b - r).max(axis=2)
    m = (cv2.GaussianBlur((diff > 6).astype(np.float32), (0, 0), 3) > 0.2).astype(np.float32)
    m = cv2.GaussianBlur(m, (0, 0), 4)[..., None]
    fin = b - cv2.GaussianBlur(b, (0, 0), 1.3)
    return np.clip(r + coef * fin * m, 0, 255).astype(np.uint8)


def appliquer(anim: Path, empreinte_f: Path, sortie: Path, texture: float = 0.8) -> None:
    from insightface.app.common import Face
    from insightface.model_zoo import get_model
    info = json.loads(subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                                      "stream=width,height", "-of", "json", str(anim)], capture_output=True, check=True).stdout)["streams"][0]
    w, h = info["width"], info["height"]
    brut = subprocess.run(["ffmpeg", "-v", "error", "-i", str(anim), "-f", "rawvideo", "-pix_fmt", "bgr24", "-"],
                          capture_output=True, check=True).stdout
    images = np.frombuffer(brut, np.uint8).reshape(-1, h, w, 3)
    # Détection à une taille proche de l'image (multiples de 32), pour un visage d'une centaine de pixels.
    det = (min(640, w // 32 * 32), min(1152, h // 32 * 32))
    app = analyse(det)
    swapper = get_model(str(RACINE / "inswapper_128.onnx"), providers=["CPUExecutionProvider"])
    source = Face(embedding=np.load(empreinte_f)["empreinte"])  # normed_embedding en découle (propriété)
    sortie.parent.mkdir(parents=True, exist_ok=True)
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr24", "-s", f"{w}x{h}", "-r", "30",
                            "-i", "-", "-c:v", "libx264", "-crf", "10", "-preset", "slow", "-pix_fmt", "yuv420p",
                            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", str(sortie)],
                           stdin=subprocess.PIPE)
    centre, taille, manques, scores = None, None, 0, []
    for im in images:
        im = np.ascontiguousarray(im)
        faces = app.get(im)
        if faces:
            if centre is None:
                f = max(faces, key=lambda f: (f.bbox[2] - f.bbox[0]) * (f.bbox[3] - f.bbox[1]))
            else:
                c = np.array([[(f.bbox[0] + f.bbox[2]) / 2, (f.bbox[1] + f.bbox[3]) / 2] for f in faces])
                k = int(np.argmin(np.linalg.norm(c - centre, axis=1)))
                f = faces[k] if np.linalg.norm(c[k] - centre) < 2 * taille else None
        else:
            f = None
        if f is None:
            manques += 1
            out = im
        else:
            centre = np.array([(f.bbox[0] + f.bbox[2]) / 2, (f.bbox[1] + f.bbox[3]) / 2])
            taille = float(f.bbox[3] - f.bbox[1])
            scores.append(float(f.det_score))
            out = swapper.get(im, f, source, paste_back=True)
            if texture > 0:
                out = texturer(im, out, texture)
        enc.stdin.write(np.ascontiguousarray(out).tobytes())
    enc.stdin.close()
    if enc.wait():
        raise SystemExit("encodage en échec")
    print(json.dumps({"sortie": str(sortie), "images": len(images), "sans_visage": manques, "texture": texture,
                      "detection_min": round(min(scores), 2) if scores else None}), flush=True)


def main() -> None:
    if sys.argv[1] == "empreinte":
        empreinte(Path(sys.argv[2]), [Path(p) for p in sys.argv[3:]])
    elif sys.argv[1] == "appliquer":
        appliquer(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]), float(sys.argv[5]) if len(sys.argv) > 5 else 0.8)
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
