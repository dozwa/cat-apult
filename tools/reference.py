#!/usr/bin/env python3
"""Referenzwerte für den Rechenkern, gerechnet mit helper.py aus dem Repo PM_QM (statsmodels, SciPy).

    python3 tools/reference.py "<PM_QM>/02_Katapult-Versuch"

Schreibt crates/sta-stats/tests/fixtures/reference.json. Nur bei Änderungen an den Fällen neu laufen lassen.
"""
import contextlib
import io
import json
import math
import sys
import warnings
from pathlib import Path

warnings.filterwarnings("ignore")
sys.dont_write_bytecode = True
quelle = Path(sys.argv[1]).resolve()
sys.path[:0] = [str(quelle), str(quelle / "tests"), str(quelle / "catapult" / "src")]

import matplotlib  # noqa: E402

matplotlib.use("Agg")
import numpy as np  # noqa: E402
import pandas as pd  # noqa: E402
from scipy import stats  # noqa: E402

import helper  # noqa: E402
import virtuelle_gruppe as vg  # noqa: E402

helper.speichere_fortschritt = lambda *_: None  # keine Dateien im Quell-Repo anfassen
rng = np.random.default_rng(20270422)


def zahl(x):
    x = float(x)
    return x if math.isfinite(x) else None


def liste(x):
    return [float(v) for v in x]


def reihen():
    faelle = {f"normal_{n}": rng.normal(300, 5, n) for n in (3, 4, 5, 6, 8, 10, 11, 12, 15, 25, 50, 200)}
    faelle["schief_10"] = 280 + rng.exponential(12, 10)
    faelle["schief_30"] = 280 + rng.exponential(12, 30)
    faelle["gerundet_15"] = np.round(rng.normal(300, 2, 15))
    faelle["ausreisser_12"] = np.append(rng.normal(300, 3, 11), 360.0)
    ergebnis = {}
    for name, x in faelle.items():
        x = np.asarray(x, dtype=float)
        w, p = stats.shapiro(x)
        imr = helper.berechne_imr(x)
        cpk = helper.berechne_cpk(x, 315.0, 285.0)
        (osm, _), (steigung, achse, _) = stats.probplot(x)
        ergebnis[name] = {
            "x": liste(x), "mean": zahl(np.mean(x)), "sd": zahl(np.std(x, ddof=1)), "w": zahl(w), "p": zahl(p),
            "mr_bar": zahl(imr["mr_bar"]), "ucl": zahl(imr["ucl_i"]), "lcl": zahl(imr["lcl_i"]),
            "ucl_mr": zahl(imr["ucl_mr"]), "outside": int(imr["ausserhalb_i"]),
            "ranges_outside": int(imr["ausserhalb_mr"]), "cp": zahl(cpk["cp"]), "cpk": zahl(cpk["cpk"]),
            "osm": liste(osm), "slope": zahl(steigung), "intercept": zahl(achse),
        }
    return ergebnis


def messsystem():
    faelle = {}

    def fall(name, teile, personen, je, sigma_person, sigma_fehler, fehlt=()):
        wuerfe, bias = rng.normal(300, 6, teile), rng.normal(0, sigma_person, personen)
        zeilen = [(t, p, wuerfe[t] + bias[p] + rng.normal(0, sigma_fehler))
                  for t in range(teile) for p in range(personen) for _ in range(je)]
        zeilen = [z for i, z in enumerate(zeilen) if i not in fehlt]
        g = helper.analysiere_gage_rr(pd.DataFrame(zeilen, columns=["Wurf_ID", "Person", "Messwert"]))
        assert "fehler" not in g, (name, g)
        faelle[name] = {"readings": [[t, p, float(v)] for t, p, v in zeilen]} | {
            k: zahl(g[q]) for k, q in dict(
                var_part="var_teil", var_repeatability="var_repeatability", var_reproducibility="var_reproducibility",
                var_interaction="var_interact", var_total="var_total", percent_grr="pct_grr").items()}

    fall("je_einmal", 10, 3, 1, 1.0, 0.8)
    fall("je_einmal_vier", 10, 4, 1, 0.0, 1.5)
    fall("je_zweimal", 6, 3, 2, 1.5, 0.8)
    fall("luecken", 10, 3, 1, 1.0, 0.8, fehlt=(4, 17))
    return faelle


def term(name, namen):
    if name == "Intercept":
        return "mean"
    if name == "Kruemmung":
        return "curvature"
    if name.endswith("_sq"):
        return f"sq{namen.index(name[:-3])}"
    return "x".join(str(namen.index(t)) for t in name.split(":"))


def modellwerte(m, namen):
    t = lambda reihe: {term(k, namen): zahl(v) for k, v in reihe.items()}  # noqa: E731
    press = helper.berechne_press_r2(m)
    return {
        "params": t(m.params), "se": t(m.bse), "p": t(m.pvalues), "r2": zahl(m.rsquared),
        "r2_adj": zahl(m.rsquared_adj), "sigma": zahl(math.sqrt(m.mse_resid)), "df": int(m.df_resid),
        "r2_pred": zahl(press["r2_pred"]) if press.get("berechenbar") else None,
    }


def modelle():
    faelle = {}

    def fall(name, kodiert, y):
        k = kodiert.shape[1]
        namen = list("ABCDEF"[:k])
        faktoren = [{"name": n, "einheit": "", "low": -1.0, "high": 1.0} for n in namen]
        daten = pd.DataFrame(kodiert, columns=[f"{n}_coded" for n in namen])
        daten["Ergebnis"] = y
        m = helper.fitte_modell(daten, faktoren)
        klein, protokoll = helper.hierarchisches_pruning(m)
        x0 = np.array([0.4, -0.3, 0.2, 0.7, -0.6, 0.1][:k])
        erg = {"coded": kodiert.tolist(), "y": liste(y), "full": modellwerte(m, namen), "x0": liste(x0)}
        if any("Alle Terme entfernt" in zeile for zeile in protokoll):
            # helper.py meldet das, gibt aber das Modell mit dem letzten Term zurück. Erwartet wird nur der Mittelwert.
            erg["pruned"] = None
            faelle[name] = erg
            return
        erg["pruned"] = modellwerte(klein, namen)
        v = helper.prognostiziere(klein, faktoren, dict(zip(namen, x0)), werte_sind_kodiert=True)
        erg["prediction"] = {q: zahl(v[q]) for q in ("vorhersage", "ci_low", "ci_high", "pi_low", "pi_high", "sigma")}
        lof = helper.pruefe_lack_of_fit(klein, klein._daten)
        erg["lack_of_fit"] = ({q: zahl(lof[q]) for q in ("ss_pure", "ss_lof", "f_stat", "p_value")}
                              if lof.get("test_moeglich") else None)
        faelle[name] = erg

    for profil in ("praezision", "typisch", "streu", "drift"):
        p = vg.baue_analyze(profile=profil)
        spalten = [c for c in p.doe_ergebnisse.columns if c.endswith("_coded")]
        fall(f"profil_{profil}", p.doe_ergebnisse[spalten].to_numpy(float),
             p.doe_ergebnisse["Ergebnis: Weite (cm)"].to_numpy(float))

    def plan(k, wdh, mitte, design="voll", binaer=()):
        faktoren = [{"name": "ABCDEF"[i], "einheit": "", "low": -1, "high": 1, "centerpoint_moeglich": i not in binaer}
                    for i in range(k)]
        d = helper.generiere_versuchsplan(faktoren, wiederholungen=wdh, centerpoints=mitte, design=design)
        return d[[c for c in d.columns if c.endswith("_coded")]].to_numpy(float)

    ecken = np.array([[a, b] for a in (-1, 1) for b in (-1, 1)] * 3, dtype=float)
    fall("zwei_faktoren", ecken, 300 + 20 * ecken[:, 0] + 30 * ecken[:, 1] + 5 * ecken[:, 0] * ecken[:, 1]
         + rng.normal(0, 5, 12))
    x = plan(3, 3, 0)
    fall("drei_faktoren_starkes_rauschen", x, 300 + 4 * x[:, 0] + 2 * x[:, 1] + rng.normal(0, 12, len(x)))
    fall("geschuetzter_faktor", x, 300 + 30 * x[:, 0] + 15 * x[:, 0] * x[:, 1] + rng.normal(0, 3, len(x)))
    x = plan(3, 2, 4)
    rund = np.abs(x).sum(axis=1) == 0
    fall("kruemmung_gemeinsam", x, 300 + 30 * x[:, 0] - 20 * x[:, 2] + 18 * rund + rng.normal(0, 3, len(x)))
    x = plan(3, 2, 4, binaer=(1, 2))
    fall("kruemmung_ein_faktor", x, 300 + 30 * x[:, 0] - 14 * x[:, 0] ** 2 + 9 * x[:, 1] + rng.normal(0, 3, len(x)))
    x = plan(4, 2, 0)
    fall("vier_faktoren", x, 300 + 25 * x[:, 0] - 11 * x[:, 3] + 8 * x[:, 1] * x[:, 2] + rng.normal(0, 4, len(x)))
    x = plan(5, 1, 0)
    fall("fuenf_faktoren", x, 300 + 25 * x[:, 0] - 11 * x[:, 3] + 8 * x[:, 1] * x[:, 4] + rng.normal(0, 4, len(x)))
    x = plan(3, 3, 0)[2:-3]
    fall("fuenf_wuerfe_fehlen", x, 300 + 30 * x[:, 0] - 9 * x[:, 2] + rng.normal(0, 5, len(x)))
    return faelle


with contextlib.redirect_stdout(io.StringIO()):
    alles = {"series": reihen(), "gage_rr": messsystem(), "models": modelle()}
ziel = Path(__file__).resolve().parent.parent / "crates/sta-stats/tests/fixtures/reference.json"
ziel.write_text(json.dumps(alles, ensure_ascii=False, indent=1) + "\n")
print({k: len(v) for k, v in alles.items()}, ziel)
