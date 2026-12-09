"""A kitchen base cabinet, 60 cm, its worktop (journal/D-004, D-new-asset-library): its usual size; placed, the core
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

from h3d_assets import main  # noqa: E402 (needs the path above)
from h3d_kitchen import base_unit, materials  # noqa: E402


def build():
    base_unit(0.60, 1, materials())


main(build, "Base cabinet", "A kitchen base cabinet, 60 cm, its worktop.")
