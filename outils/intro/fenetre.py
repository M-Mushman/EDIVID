"""Anime une fenêtre serrée autour de la personne, puis la recolle sur la photo entière (décor prolongé), dans chaque
format : le reste de l'image reste la photo, nette et fixe, et suit le mouvement de caméra mesuré dans la fenêtre.

Pourquoi : Wan 2.2 TI2V-5B travaille en 704×1280. Sur une photo en pied animée entière, le visage n'y fait que 47 px et
les cheveux une tache de 30 px (essai du 2026-12-10, jugé très mauvais : visage déformé, cheveux informes). Dans une
fenêtre de 800 px de large autour d'elle, le visage fait 94 px et les cheveux ont deux fois plus de détail.

Usage :
  python fenetre.py preparer <photo> <x,y,l,h> <dossier>
      → <dossier>/fenetre_depart.png (704×1280, image de départ de Wan) et <dossier>/fenetre.json
  python fenetre.py composer <fenetre.json> <couche.mp4> <plaque.png> <x,y,l,h de la photo dans la plaque> <largeur> <sortie.mp4>
      couche : l'animation Wan de la fenêtre (704×1280) ou sa version au visage recollé (visage.py, toute taille) ;
      plaque : l'image étendue du format (etendue_*.png d'etendre_flux.py), mise à <largeur> pixels de large.

Composition, image par image :
1. mouvement de caméra de Wan : similitude image 0 → image n mesurée sur les bords de la fenêtre (hors de la personne),
   points SIFT et RANSAC, lissée ; la plaque entière est déplacée de même, pour que le décor reste continu au bord de
   la fenêtre quand Wan avance ou dérive ;
2. la couche est posée dans la fenêtre (position fixe dans le cadre de la caméra), fondue sur 6 % de sa largeur ;
3. l'écart moyen de couleur entre la couche et la plaque dans la bande de fondu est retiré de la couche (Wan dérive
   un peu en couleur au fil des images).
Sortie : H.264 quasi sans perte (crf 12), à reprendre par composer.py.
"""
import json
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np

WAN = (704, 1280)


def lire(video: Path) -> tuple[np.ndarray, int, int]:
    info = json.loads(subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                                      "stream=width,height", "-of", "json", str(video)],
                                     capture_output=True, check=True).stdout)["streams"][0]
    w, h = info["width"], info["height"]
    brut = subprocess.run(["ffmpeg", "-v", "error", "-i", str(video), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
                          capture_output=True, check=True).stdout
    return np.frombuffer(brut, np.uint8).reshape(-1, h, w, 3), w, h


def preparer(photo: Path, rect: tuple[int, int, int, int], dossier: Path) -> None:
    from PIL import Image
    x, y, l, h = rect
    img = Image.open(photo).convert("RGB")
    # Le rectangle demandé est ramené au rapport 704/1280 (hauteur ajustée), sans sortir de la photo.
    h = round(l * WAN[1] / WAN[0])
    if y + h > img.height:
        y = img.height - h
    assert x >= 0 and y >= 0 and x + l <= img.width and y + h <= img.height, "fenêtre hors de la photo"
    dossier.mkdir(parents=True, exist_ok=True)
    img.crop((x, y, x + l, y + h)).resize(WAN, Image.LANCZOS).save(dossier / "fenetre_depart.png")
    (dossier / "fenetre.json").write_text(json.dumps({"photo": str(photo), "rect": [x, y, l, h], "wan": list(WAN),
                                                      "echelle": round(WAN[0] / l, 4)}, indent=1))
    print(json.dumps({"fenetre": [x, y, l, h], "echelle_photo_vers_wan": round(WAN[0] / l, 3)}))


def camera(images: np.ndarray) -> np.ndarray:
    """Similitudes 3×3 image 0 → image n du décor (mouvement de caméra de Wan), lissées ; identité si rien ne bouge."""
    n, h, w = images.shape[:3]
    sift = cv2.SIFT_create(4000)
    # Décor : les bords gauche et droit de la fenêtre et le haut (ciel, collines) ; la personne est au centre.
    fond = np.zeros((h, w), np.uint8)
    fond[:, :int(0.15 * w)] = 255
    fond[:, int(0.85 * w):] = 255
    fond[:int(0.2 * h), :] = 255
    g0 = cv2.cvtColor(images[0], cv2.COLOR_RGB2GRAY)
    k0, d0 = sift.detectAndCompute(g0, fond)
    bf = cv2.BFMatcher()
    params = [[0.0, 0.0, 1.0, 0.0]]
    M_prec = np.float64([[1, 0, 0], [0, 1, 0]])
    for im in images[1:]:
        k1, d1 = sift.detectAndCompute(cv2.cvtColor(im, cv2.COLOR_RGB2GRAY), fond)
        M = None
        if d1 is not None and len(k1) >= 8:
            paires = [m for m, q in bf.knnMatch(d0, d1, k=2) if m.distance < 0.75 * q.distance]
            if len(paires) >= 12:
                a = np.float32([k0[m.queryIdx].pt for m in paires])
                b = np.float32([k1[m.trainIdx].pt for m in paires])
                M, garde = cv2.estimateAffinePartial2D(a, b, method=cv2.RANSAC, ransacReprojThreshold=2.0)
                if M is not None and garde.sum() < 12:
                    M = None
        if M is None:
            M = M_prec
        M_prec = M
        c = M @ [w / 2, h / 2, 1.0]  # où va le centre de l'image
        params.append([c[0] - w / 2, c[1] - h / 2, float(np.hypot(M[0, 0], M[1, 0])), float(np.arctan2(M[1, 0], M[0, 0]))])
    P = np.array(params)
    r = 6
    noyau = np.exp(-0.5 * (np.arange(-r, r + 1) / 2.0) ** 2)
    noyau /= noyau.sum()
    P = np.stack([np.convolve(np.pad(P[:, k], r, mode="edge"), noyau, mode="valid") for k in range(4)], axis=1)
    P -= P[0] - [0, 0, 1, 0]
    # Rien ne bouge (moins d'un pixel, moins de 0,3 % d'échelle) : identité, pour ne pas rééchantillonner la plaque.
    if np.abs(P[:, :2]).max() < 1.0 and np.abs(P[:, 2] - 1).max() < 0.003:
        P[:] = [0, 0, 1, 0]
    out = []
    for tx, ty, s, t in P:
        a, b = s * np.cos(t), s * np.sin(t)
        cx, cy = w / 2, h / 2
        out.append(np.float64([[a, -b, cx + tx - a * cx + b * cy], [b, a, cy + ty - b * cx - a * cy], [0, 0, 1]]))
    bilan = {"camera_deplacement_max_px": round(float(np.abs(P[:, :2]).max()), 1),
             "camera_echelle_fin": round(float(P[-1, 2]), 4)}
    print(json.dumps(bilan), flush=True)
    return np.array(out)


def composer(fen: dict, couche: Path, plaque: Path, photo_rect: tuple[float, float, float, float], largeur: int,
             sortie: Path) -> None:
    from PIL import Image
    pl = Image.open(plaque).convert("RGB")
    k = largeur / pl.width
    H_out = round(pl.height * k / 2) * 2
    plaque_out = np.asarray(pl.resize((largeur, H_out), Image.LANCZOS)).astype(np.float32)
    # La fenêtre dans la sortie : photo → plaque → sortie.
    px, py, pw_, ph_ = photo_rect
    pw_photo = Image.open(fen["photo"]).width
    e = pw_ / pw_photo * k  # pixels de sortie par pixel de photo
    x, y, l, h = fen["rect"]
    ox, oy, ol, oh = (px * k + x * e), (py * k + y * e), l * e, h * e
    images, lw, lh = lire(couche)
    # Caméra : mesurée à la définition de Wan (la couche au visage recollé a le même décor).
    petites = images if lw == WAN[0] else np.stack([cv2.resize(im, WAN, interpolation=cv2.INTER_AREA) for im in images])
    S = np.float64([[ol / WAN[0], 0, ox], [0, oh / WAN[1], oy], [0, 0, 1]])
    cams = [S @ C @ np.linalg.inv(S) for C in camera(petites)]
    # Surcadrage : un recul ou un déplacement de la caméra découvrirait les bords de la plaque ; toute l'image est
    # agrandie (autour de son centre) juste assez pour que la plaque couvre toujours le cadre, en un seul rééchantillonnage.
    z = 1.0
    for C in cams:
        s_c = float(np.hypot(C[0, 0], C[1, 0]))
        centre = C @ [largeur / 2, H_out / 2, 1.0]
        tx, ty = abs(centre[0] - largeur / 2), abs(centre[1] - H_out / 2)
        z = max(z, (1 + 2 * max(tx / largeur, ty / H_out)) / s_c)
    z = min(z, 1.12)  # au-delà, le mouvement de Wan n'est plus un mouvement de caméra
    Z = np.float64([[z, 0, largeur / 2 * (1 - z)], [0, z, H_out / 2 * (1 - z)], [0, 0, 1]])
    cams = [Z @ C for C in cams]
    ox, oy, ol, oh = largeur / 2 + (ox - largeur / 2) * z, H_out / 2 + (oy - H_out / 2) * z, ol * z, oh * z
    A = np.float64([[ol / lw, 0, ox], [0, oh / lh, oy]])  # couche → sortie (surcadrée)
    # Masque de la fenêtre, fondu sur 6 % de sa largeur vers l'intérieur.
    f = 0.06 * ol
    xs = np.arange(largeur) + 0.5
    ys = np.arange(H_out) + 0.5
    mx = np.clip(np.minimum(xs - ox, ox + ol - xs) / f, 0, 1)
    my = np.clip(np.minimum(ys - oy, oy + oh - ys) / f, 0, 1)
    m = np.minimum(mx[None, :], my[:, None]).astype(np.float32)
    m = m * m * (3 - 2 * m)
    bande = (m > 0.05) & (m < 0.95)
    m3 = m[..., None]
    sortie.parent.mkdir(parents=True, exist_ok=True)
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{largeur}x{H_out}",
                            "-r", "30", "-i", "-", "-c:v", "libx264", "-crf", "12", "-preset", "slow", "-pix_fmt", "yuv420p",
                            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", str(sortie)],
                           stdin=subprocess.PIPE)
    ecarts = []
    for im, C in zip(images, cams):
        fond = plaque_out if np.allclose(C, np.eye(3), atol=1e-9) else cv2.warpAffine(
            plaque_out, C[:2], (largeur, H_out), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REFLECT)
        couche_out = cv2.warpAffine(im, A, (largeur, H_out), flags=cv2.INTER_LANCZOS4, borderMode=cv2.BORDER_REFLECT).astype(np.float32)
        d = (fond[bande] - couche_out[bande]).mean(axis=0)
        ecarts.append(d)
        couche_out += d
        out = fond * (1 - m3) + couche_out * m3
        enc.stdin.write(np.clip(out, 0, 255).astype(np.uint8).tobytes())
    enc.stdin.close()
    if enc.wait():
        raise SystemExit("encodage en échec")
    print(json.dumps({"sortie": str(sortie), "taille": [largeur, H_out], "fenetre_sortie": [round(ox), round(oy), round(ol), round(oh)],
                      "surcadrage": round(z, 4), "ecart_couleur_max": round(float(np.abs(np.array(ecarts)).max()), 1)}), flush=True)


def main() -> None:
    if sys.argv[1] == "preparer":
        preparer(Path(sys.argv[2]), tuple(int(v) for v in sys.argv[3].split(",")), Path(sys.argv[4]))
    elif sys.argv[1] == "composer":
        fen = json.loads(Path(sys.argv[2]).read_text())
        composer(fen, Path(sys.argv[3]), Path(sys.argv[4]), tuple(float(v) for v in sys.argv[5].split(",")),
                 int(sys.argv[6]), Path(sys.argv[7]))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
