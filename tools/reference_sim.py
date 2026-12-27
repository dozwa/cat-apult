#!/usr/bin/env python3
"""Mittlere Weiten des Python-Simulators als Referenz: python3 tools/reference_sim.py "<PM_QM>/02_Katapult-Versuch" """
import json
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(sys.argv[1]) / "catapult" / "src"))
import numpy as np  # noqa: E402
from statapult.factors import ALL_FACTORS  # noqa: E402
from statapult.physics import compute_distance  # noqa: E402

namen = {"abzugswinkel": "pull_angle", "stoppwinkel": "stop_angle", "gummiband_position": "band_position",
         "becherposition": "cup_position", "pin_hoehe": "pivot_height", "ballgewicht": "ball_weight"}
rng = np.random.default_rng(7)
faelle = [{"settings": [], "distance": compute_distance({})}]
for _ in range(60):
    s = {k: float(rng.uniform(ALL_FACTORS[k].low, ALL_FACTORS[k].high)) for k in namen if rng.random() < 0.8}
    faelle.append({"settings": [[namen[k], v] for k, v in s.items()], "distance": compute_distance(s)})
ziel = Path(__file__).resolve().parent.parent / "crates/sta-sim/tests/reference.json"
ziel.write_text(json.dumps(faelle, indent=1) + "\n")
print(len(faelle), ziel)
