"""The door kit: a frame, a leaf and a lever handle on each side (journal/D-004, D-new-asset-library).

The core assembles it for any door: its frame stretched to the opening, its width kept (`frame`); the leaf, one to
three of them, stretched within; each handle at its size on its leaf's latch side. Each object's role is its name's
prefix (`jamb`, `head`, `leaf`, `handle`). Modelled hinged at its -x end, its handle at +x; the origin on the floor at
the middle of the opening, the door in the x-z plane, its thickness along y, as it sits in a wall running along x.
`--width` and `--height` are the leaf's, in metres (French standard leaf: 0.83 x 2.04).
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

FRAME_WIDTH = 0.06  # the jambs' and head's face, metres
FRAME_DEPTH = 0.09  # how deep the frame sits in the wall
LEAF_THICKNESS = 0.04
CLEARANCE = 0.005  # the gap between leaf and frame
HANDLE_HEIGHT = 1.0  # from the floor
HANDLE_INSET = 0.07  # from the leaf's edge


def options(parser):
    parser.add_argument("--width", type=float, default=0.83, help="leaf width, metres")
    parser.add_argument("--height", type=float, default=2.04, help="leaf height, metres")


def build(width, height):
    frame = h3d_assets.material("frame", (0.93, 0.92, 0.89), roughness=0.5)
    leaf = h3d_assets.material("leaf", (0.96, 0.95, 0.92), roughness=0.45)
    handle = h3d_assets.material("handle", (0.75, 0.76, 0.78), roughness=0.25, metallic=1.0)

    jamb_x = width / 2 + CLEARANCE + FRAME_WIDTH / 2
    jamb_height = height + CLEARANCE + FRAME_WIDTH
    for side, x in (("left", -jamb_x), ("right", jamb_x)):
        h3d_assets.box(f"jamb_{side}", (FRAME_WIDTH, FRAME_DEPTH, jamb_height), (x, 0.0, jamb_height / 2), frame)
    head_width = width + 2 * (CLEARANCE + FRAME_WIDTH)
    h3d_assets.box(
        "head",
        (head_width, FRAME_DEPTH, FRAME_WIDTH),
        (0.0, 0.0, height + CLEARANCE + FRAME_WIDTH / 2),
        frame,
    )

    h3d_assets.box("leaf", (width, LEAF_THICKNESS, height), (0.0, 0.0, CLEARANCE + height / 2), leaf)

    lever_x = width / 2 - HANDLE_INSET
    for side, sign in (("front", -1.0), ("back", 1.0)):
        face = sign * (LEAF_THICKNESS / 2)
        h3d_assets.box(
            f"handle_rose_{side}",
            (0.05, 0.01, 0.05),
            (lever_x, face + sign * 0.005, HANDLE_HEIGHT),
            handle,
        )
        h3d_assets.box(
            f"handle_lever_{side}",
            (0.12, 0.018, 0.018),
            (lever_x - 0.05, face + sign * 0.04, HANDLE_HEIGHT),
            handle,
        )
        h3d_assets.box(
            f"handle_neck_{side}",
            (0.018, 0.035, 0.018),
            (lever_x, face + sign * 0.0225, HANDLE_HEIGHT),
            handle,
        )


def main():
    args = h3d_assets.arguments("The door kit.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.height))
    h3d_assets.describe("Door", kind="kit", frame=FRAME_WIDTH, profile=0.0)
    h3d_assets.finish(args)


main()
