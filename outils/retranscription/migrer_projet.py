"""Reporte le montage d'un rush sur une nouvelle transcription de ce rush.

Usage :
  migrer_projet.py vider   <projet.json> <rush> <sortie.json>
      retire du projet tout ce qui est attaché aux phrases du rush (pour lire les nouvelles phrases brutes).
  migrer_projet.py reporter <projet.json> <rush> <vue_avant.json> <vue_nouvelle.json> <sortie.json>
      vue_avant : la vue du projet avant le changement (phrases telles que la personne les voyait) ;
      vue_nouvelle : la vue du projet vidé, servie avec la nouvelle analyse (nouvelles phrases brutes).

Règle : une ancienne phrase dont les mots se retrouvent à l'identique (mêmes mots, mêmes instants) est reconstituée
telle quelle, soudures et réglages de mots compris. Ailleurs, les nouvelles phrases prennent, d'après leur position
dans la vidéo, ce qui ne dépend pas des mots : gardée ou retirée, style de coupe, cadre, mouvement, transition
d'entrée, parties. Les soudures et les réglages de mots posés sur un texte faux sont abandonnés.

Les phrases qui ne font que compter (« 3, », « 4, », « Encore. ») et qui se suivent sont soudées en un seul bloc : la
transcription en fait sinon une phrase par nombre dès que la personne marque un temps entre deux.
"""
import json
import re
import sys


def norme(mot: str) -> str:
    return re.sub(r"[^\w']+", "", mot.lower().replace("’", "'"), flags=re.UNICODE)


NOMBRES = set("un une deux trois quatre cinq six sept huit neuf dix onze douze treize quatorze quinze seize vingt".split())


def compte(ph: dict) -> bool:
    """Vrai si la phrase ne fait que compter : des nombres, « encore », « et »."""
    mots = [norme(m[2]) for m in ph["mots"]]
    mots = [m for m in mots if m]
    return bool(mots) and all(m.isdigit() or m in NOMBRES or m in ("encore", "et") for m in mots)


def du_rush(cle: str, rush: str) -> bool:
    return cle.startswith(rush + ":")


def vider(p: dict, rush: str) -> dict:
    p["fusions"] = [c for c in p.get("fusions", []) if not du_rush(c, rush)]
    for champ in ("coupures", "corrections"):
        if champ in p:
            p[champ] = {c: v for c, v in p[champ].items() if not du_rush(c, rush)}
    m = p.get("montage")
    if m:
        m["phrases"] = [d for d in m["phrases"] if not du_rush(d["cle"], rush)]
        m["accroche"] = [c for c in m.get("accroche", []) if not du_rush(c, rush)]
    return p


def reporter(p: dict, rush: str, avant: dict, nouvelle: dict) -> tuple[dict, dict]:
    anciennes = [ph for ph in avant["phrases"] if ph["rush"] == rush]
    neuves = [ph for ph in nouvelle["phrases"] if ph["rush"] == rush]
    chapitres = {c["cle"]: c for c in (p.get("montage") or {}).get("chapitres", []) if du_rush(c["cle"], rush)}
    accroche = [c for c in (p.get("montage") or {}).get("accroche", []) if du_rush(c, rush)]
    p = vider(p, rush)
    m = p["montage"]
    bilan = {"anciennes": len(anciennes), "neuves": len(neuves), "intactes": 0, "refaites": 0, "soudures": 0}

    def recouvrement(a, b):
        return max(0.0, min(a["t1"], b["t1"]) - max(a["t0"], b["t0"]))

    # À chaque nouvelle phrase, l'ancienne qu'elle recouvre le plus (à défaut, la plus proche dans le temps).
    def ancienne_de(n):
        meilleure = max(anciennes, key=lambda a: recouvrement(a, n))
        if recouvrement(meilleure, n) > 0:
            return meilleure
        milieu = (n["t0"] + n["t1"]) / 2
        return min(anciennes, key=lambda a: min(abs(a["t0"] - milieu), abs(a["t1"] - milieu)))

    groupes: dict[str, list] = {}
    for n in neuves:
        groupes.setdefault(ancienne_de(n)["cle"], []).append(n)

    premiere_de: dict[str, str] = {}
    for a in anciennes:
        suite = groupes.get(a["cle"], [])
        if not suite:
            continue
        premiere_de[a["cle"]] = suite[0]["cle"]
        d = a.get("decision") or {"garder": True, "regime": "respiration", "cadre": "large", "transition": None, "mots_forts": []}
        mots_neufs = [x for n in suite for x in n["mots"]]
        identique = len(mots_neufs) == len(a["mots"]) and all(
            norme(x[2]) == norme(y[2]) and abs(x[0] - y[0]) <= 0.4 for x, y in zip(mots_neufs, a["mots"]))
        if identique:
            bilan["intactes"] += 1
            m["phrases"].append({**d, "cle": suite[0]["cle"]})
            for n in suite[:-1]:
                p["fusions"].append(n["cle"])
                bilan["soudures"] += 1
            for n in suite[1:]:
                m["phrases"].append({"cle": n["cle"], "garder": d["garder"], "regime": d["regime"], "cadre": d["cadre"],
                                     "transition": None, "mots_forts": []})
        else:
            bilan["refaites"] += 1
            for k, n in enumerate(suite):
                neuf = {"cle": n["cle"], "garder": d["garder"], "regime": d["regime"], "cadre": d["cadre"],
                        "transition": d.get("transition") if k == 0 else None, "mots_forts": d.get("mots_forts", [])}
                if d.get("mouvement"):
                    neuf["mouvement"] = d["mouvement"]
                if k == 0 and d.get("transition_choisie"):
                    neuf["transition_choisie"] = d["transition_choisie"]
                m["phrases"].append(neuf)

    # Les comptes qui se suivent forment un seul bloc.
    deja = set(p["fusions"])
    for n, suivante in zip(neuves, neuves[1:]):
        if compte(n) and compte(suivante) and n["cle"] not in deja:
            p["fusions"].append(n["cle"])
            bilan["soudures"] += 1

    for cle, c in chapitres.items():
        if cle in premiere_de:
            c["cle"] = premiere_de[cle]
    m["accroche"] = m.get("accroche", []) + [premiere_de[c] for c in accroche if c in premiere_de]
    return p, bilan


def main() -> None:
    mode, chemin, rush = sys.argv[1:4]
    p = json.load(open(chemin))
    if mode == "vider":
        json.dump(vider(p, rush), open(sys.argv[4], "w"), ensure_ascii=False)
    else:
        p, bilan = reporter(p, rush, json.load(open(sys.argv[4])), json.load(open(sys.argv[5])))
        json.dump(p, open(sys.argv[6], "w"), ensure_ascii=False)
        print(json.dumps(bilan, ensure_ascii=False))


if __name__ == "__main__":
    main()
