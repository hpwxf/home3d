"""A kitchen wall cabinet, 60 cm, hung above the worktop (journal/D-004, D-new-asset-library): its usual size; placed,
the core scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import box, main  # noqa: E402 (needs the path above)
from h3d_kitchen import materials  # noqa: E402


def build():
    mats = materials()
    box("carcass", (0.60, 0.31, 0.70), (0.0, 0.01, 0.35), mats["carcass"])
    box("door", (0.596, 0.02, 0.70), (0.0, -0.155, 0.35), mats["front"])
    box("handle", (0.012, 0.025, 0.14), (0.25, -0.175, 0.10), mats["handle"])


main(build, "Wall cabinet", "A kitchen wall cabinet, 60 cm, hung above the worktop.", placement="wall", height=1.45)
