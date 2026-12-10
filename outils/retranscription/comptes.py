"""Sur un rush de séance : soude les blocs où l'on compte à voix haute, et retire les nombres comptés des sous-titres.

Usage : comptes.py <adresse du serveur> <fichier de témoins (cookies curl)> <projet> <rush> [--essai]

Un bloc « compte » s'il contient au moins deux nombres d'affilée, ou s'il n'est fait que de nombres, « encore », « et ».
Les blocs qui comptent et se suivent sont soudés. Puis, dans chaque bloc du rush, les nombres comptés sont retirés des
sous-titres : ceux d'une suite de nombres, ceux qui forment une incise à eux seuls (« Deux, plus tu lèves la jambe »),
un chiffre en tête de bloc. Un nombre pris dans une phrase reste (« On fait 20, c'est parti », « les deux bras »,
« Encore deux fois »). « Encore » reste affiché ; le « et » d'un compte (« 9 et 10 ») part avec les nombres.
"""
import json
import re
import subprocess
import sys

NOMBRES = set("deux trois quatre cinq six sept huit neuf dix onze douze treize quatorze quinze seize vingt trente quarante cinquante".split())
UNITES = set("minutes minute secondes seconde fois ans an derniers dernières dernier dernière répétitions séries série".split())
LIENS = {"et", "encore"}


def norme(mot: str) -> str:
    return re.sub(r"[^\w']+", "", mot.lower().replace("’", "'"), flags=re.UNICODE)


def ponctue(mot: str) -> bool:
    return mot.rstrip().endswith((".", ",", "!", "?", ";", ":"))


def nombres(mots: list[str]) -> list[bool]:
    """Pour chaque mot : est-ce un nombre ? « un » et « une » seulement au contact d'un autre nombre."""
    n = [norme(m) for m in mots]
    sur = [x.isdigit() or x in NOMBRES for x in n]
    res = list(sur)
    for i, x in enumerate(n):
        if x in ("un", "une"):
            voisins = [j for j in (i - 1, i + 1) if 0 <= j < len(n)]
            res[i] = any(sur[j] for j in voisins) or len(n) == 1
    return res


def comptes(mots: list[str]) -> list[int]:
    """Rangs des mots à retirer des sous-titres."""
    n = [norme(m) for m in mots]
    nb = nombres(mots)
    retires = set()

    def voisin(i: int, pas: int) -> bool:
        j = i + pas
        while 0 <= j < len(n) and n[j] in LIENS:
            j += pas
        return 0 <= j < len(n) and nb[j] and abs(j - i) <= 2

    for i in range(len(n)):
        if not nb[i]:
            continue
        suite = voisin(i, -1) or voisin(i, 1)
        incise = ponctue(mots[i]) and (i == 0 or ponctue(mots[i - 1]))
        tete = i == 0 and n[i].isdigit() and not (len(n) > 1 and n[1] in UNITES)
        seul = len(n) == 1
        if suite or incise or tete or seul:
            retires.add(i)
    for i in range(len(n)):
        if n[i] == "et":
            avant = i == 0 or (i - 1) in retires
            apres = i == len(n) - 1 or (i + 1) in retires
            if avant and apres and ((i - 1) in retires or (i + 1) in retires or len(n) == 1):
                retires.add(i)
    return sorted(retires)


def compte(mots: list[str]) -> bool:
    n = [norme(m) for m in mots]
    nb = nombres(mots)
    if n and all(b or x in LIENS for b, x in zip(nb, n)):
        return True
    return any(a and b for a, b in zip(nb, nb[1:]))


def main() -> None:
    serveur, temoins, projet, rush = sys.argv[1:5]
    essai = "--essai" in sys.argv

    def appel(methode: str, chemin: str, corps=None):
        cmd = ["curl", "-s", "-b", temoins, "-X", methode, "-H", "X-EDIVID: 1", "-H", "Content-Type: application/json", serveur + chemin]
        if corps is not None:
            cmd += ["-d", json.dumps(corps)]
        r = json.loads(subprocess.run(cmd, capture_output=True, text=True, check=True).stdout)
        if isinstance(r, dict) and r.get("erreur"):
            raise SystemExit(f"{chemin} {corps} → {r['erreur']}")
        return r

    def phrases():
        return [ph for ph in appel("GET", f"/api/projets/{projet}")["phrases"] if ph["rush"] == rush]

    ps = phrases()
    soudures = 0
    tete = None
    for ph, suivante in zip(ps, ps[1:]):
        if compte([m[2] for m in ph["mots"]]) and compte([m[2] for m in suivante["mots"]]):
            tete = tete or ph["cle"]
            soudures += 1
            if not essai:
                appel("POST", f"/api/projets/{projet}/fusion", {"cle": tete, "sens": "suivante"})
        else:
            tete = None
    ps = phrases() if not essai else ps
    retires = blocs = 0
    for ph in ps:
        d = ph.get("decision") or {}
        mots = [m[2] for m in ph["mots"]]
        nouveaux = sorted(set(d.get("masques") or []) | set(comptes(mots)))
        if nouveaux != sorted(d.get("masques") or []):
            blocs += 1
            retires += len(nouveaux) - len(d.get("masques") or [])
            if not essai:
                appel("POST", f"/api/projets/{projet}/phrase", {"cle": ph["cle"], "masques": nouveaux})
    print(json.dumps({"blocs_avant": len(ps) if essai else None, "soudures": soudures, "blocs_modifies": blocs, "mots_retires": retires}, ensure_ascii=False))


if __name__ == "__main__":
    main()
