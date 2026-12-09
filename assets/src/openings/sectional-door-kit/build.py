"""The sectional door kit: a garage door's frame and one of its leaf's sections, ribbed, with a grip on each face
(journal/D-004, D-011).

The core assembles it for any door whose leaf is sectional: its frame stretched to the opening, its width kept
(`frame`); the leaf from the floor to under the head, across the frame's inside, cut into as many sections as the
height holds of this one's, each this section scaled onto it; each grip at its size, at its height above the floor,
in the leaf's middle. Each object's role is its name's prefix (`jamb`, `head`, `section`, `handle`). Modelled running
up to its +y face, the room's, its outside at -y; the origin on the floor at the middle of the opening, the door in
the x-z plane, its thickness along y, as it sits in a wall running along x. A generic design: a ribbed steel leaf in
a plain frame. `--width` and `--height` are the frame's, in metres (a common single garage's: 2.4 x 2.0).
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

import h3d_assets  # noqa: E402 (needs the path above)

FRAME_WIDTH = 0.05  # the jambs' and head's face, metres
FRAME_DEPTH = 0.08
SECTION_HEIGHT = 0.5  # one section of the leaf, which the core repeats up to the head
SECTION_THICKNESS = 0.04
RIB_DEPTH = 0.006  # how far a rib stands out of the section's outer face
RIB_HEIGHT = 0.012
SEAM_HEIGHT = 0.008  # the lip along a section's top, where the next one meets it
GRIP_HEIGHT = 0.25  # from the floor, in the lowest section


def options(parser):
    parser.add_argument("--width", type=float, default=2.4, help="the frame's outer width, metres")
    parser.add_argument("--height", type=float, default=2.0, help="the frame's outer height, metres")


def build(width, height):
    frame = h3d_assets.material("frame", (0.55, 0.56, 0.57), roughness=0.5, metallic=0.5)
    leaf = h3d_assets.material("leaf", (0.92, 0.92, 0.9), roughness=0.4, metallic=0.3)
    handle = h3d_assets.material("handle", (0.12, 0.12, 0.13), roughness=0.35)

    half = width / 2
    for side, x in (("left", -half + FRAME_WIDTH / 2), ("right", half - FRAME_WIDTH / 2)):
        h3d_assets.box(f"jamb_{side}", (FRAME_WIDTH, FRAME_DEPTH, height), (x, 0.0, height / 2), frame)
    inner = width - 2 * FRAME_WIDTH
    h3d_assets.box("head", (inner, FRAME_DEPTH, FRAME_WIDTH), (0.0, 0.0, height - FRAME_WIDTH / 2), frame)

    # One section at the leaf's foot, behind the frame's middle towards the room: its panel, two ribs and the seam
    # on its outer face.
    back = SECTION_THICKNESS / 2
    h3d_assets.box(
        "section_panel",
        (inner, SECTION_THICKNESS, SECTION_HEIGHT),
        (0.0, back, SECTION_HEIGHT / 2),
        leaf,
    )
    face = back - SECTION_THICKNESS / 2
    for name, z in (("lower", SECTION_HEIGHT / 3), ("upper", 2 * SECTION_HEIGHT / 3)):
        h3d_assets.box(
            f"section_rib_{name}",
            (inner, RIB_DEPTH, RIB_HEIGHT),
            (0.0, face - RIB_DEPTH / 2, z),
            leaf,
        )
    h3d_assets.box(
        "section_seam",
        (inner, RIB_DEPTH / 2, SEAM_HEIGHT),
        (0.0, face - RIB_DEPTH / 4, SECTION_HEIGHT - SEAM_HEIGHT / 2),
        leaf,
    )

    # A grip on each face, in the middle.
    outer = face - RIB_DEPTH
    inside = back + SECTION_THICKNESS / 2
    for side, y, sign in (("outside", outer, -1.0), ("inside", inside, 1.0)):
        h3d_assets.box(f"handle_plate_{side}", (0.06, 0.008, 0.16), (0.0, y + sign * 0.004, GRIP_HEIGHT), handle)
        h3d_assets.box(f"handle_grip_{side}", (0.022, 0.03, 0.12), (0.0, y + sign * 0.023, GRIP_HEIGHT), handle)


def main():
    args = h3d_assets.arguments("The sectional door kit.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.height))
    h3d_assets.describe("Sectional door", kind="kit", frame=FRAME_WIDTH, profile=0.0)
    h3d_assets.finish(args)


main()
