"""Remplace les mots d'une analyse de rush par une nouvelle transcription, sans refaire le reste (visages, dimensions).

Usage : nouvelle_analyse.py <analyse.json d'origine> <mots.json> <enveloppe.f32> <analyse.json de sortie>
L'énergie de chaque mot (« db ») est recalculée comme dans capteurs/analyse.py : niveau maximal du mot dans l'enveloppe,
rapporté à la médiane des mots du rush.
"""
import json
import sys

import numpy as np

PAS_ENVELOPPE = 0.01


def main() -> None:
    origine, nouveaux, enveloppe, sortie = sys.argv[1:5]
    analyse = json.load(open(origine))
    mots = [{"t0": m["t0"], "t1": m["t1"], "mot": m["mot"], "p": round(m["p"], 2)} for m in json.load(open(nouveaux))["mots"] if m["mot"]]
    env = np.fromfile(enveloppe, dtype="<f4")
    niveaux = []
    for m in mots:
        a = int(m["t0"] / PAS_ENVELOPPE)
        b = max(int(m["t1"] / PAS_ENVELOPPE), a + 1)
        tranche = env[a:b]
        niveaux.append(float(tranche.max()) if len(tranche) else -70.0)
    mediane = float(np.median(niveaux)) if niveaux else 0.0
    for m, n in zip(mots, niveaux):
        m["db"] = round(n - mediane, 1)
    analyse["mots"] = mots
    json.dump(analyse, open(sortie, "w"), ensure_ascii=False)
    print(len(mots), "mots écrits dans", sortie)


if __name__ == "__main__":
    main()
