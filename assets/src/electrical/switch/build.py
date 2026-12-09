"""A light switch, its plate and its rocker (journal/D-004, D-new-asset-library): its usual size; placed, the core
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


def build():
    plate = material("plate", (0.96, 0.96, 0.95), roughness=0.4)
    rocker = material("rocker", (0.98, 0.98, 0.98), roughness=0.3)
    box("plate", (0.08, 0.012, 0.08), (0.0, 0.0, 0.04), plate)
    box("rocker", (0.045, 0.008, 0.05), (0.0, -0.01, 0.04), rocker)


main(build, "Switch", "A light switch, its plate and its rocker.", placement="wall", height=1.1)
