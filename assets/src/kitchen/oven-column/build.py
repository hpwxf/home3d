"""A tall kitchen column holding a built-in oven (journal/D-004, D-new-asset-library): its usual size; placed, the core
scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import box, main, material  # noqa: E402 (needs the path above)
from h3d_kitchen import materials  # noqa: E402


def build():
    mats = materials()
    glass = material("oven", (0.06, 0.06, 0.07), roughness=0.1)
    box("carcass", (0.60, 0.58, 2.10), (0.0, 0.01, 1.05), mats["carcass"])
    box("door_low", (0.596, 0.02, 0.76), (0.0, -0.29, 0.48), mats["front"])
    box("oven", (0.596, 0.02, 0.60), (0.0, -0.29, 1.17), glass)
    box("handle_oven", (0.45, 0.03, 0.015), (0.0, -0.31, 1.42), mats["handle"])
    box("door_high", (0.596, 0.02, 0.62), (0.0, -0.29, 1.78), mats["front"])


main(build, "Oven column", "A tall kitchen column holding a built-in oven.")
