"""What the kitchen's units share (journal/D-004): their materials, named by role, and a base unit's carcass,
plinth, worktop, doors and handles, at the usual sizes (a worktop 90 cm high and 62 cm deep), the front facing -y.
"""

from h3d_assets import box, material


def materials():
    """The units' materials: their fronts, their carcass, the worktop and the handles."""
    return {
        "front": material("front", (0.86, 0.85, 0.81), roughness=0.5),
        "carcass": material("carcass", (0.92, 0.92, 0.9), roughness=0.6),
        "worktop": material("worktop", (0.42, 0.33, 0.24), roughness=0.55),
        "handle": material("handle", (0.72, 0.73, 0.75), roughness=0.3, metallic=1.0),
    }


def base_unit(width, doors, mats):
    """A base unit `width` metres wide, centred on x = 0: its carcass on a recessed plinth, its worktop, `doors` doors
    side by side, each with its handle on its latch side."""
    box("carcass", (width, 0.56, 0.76), (0.0, 0.02, 0.48), mats["carcass"])
    box("plinth", (width - 0.02, 0.50, 0.10), (0.0, 0.05, 0.05), mats["carcass"])
    box("worktop", (width, 0.62, 0.04), (0.0, 0.0, 0.88), mats["worktop"])
    door = width / doors
    for i in range(doors):
        centre = -width / 2 + door * (i + 0.5)
        latch = door / 2 - 0.05 if i % 2 == 0 else -(door / 2 - 0.05)
        box(f"door_{i}", (door - 0.004, 0.02, 0.74), (centre, -0.27, 0.48), mats["front"])
        box(f"handle_{i}", (0.012, 0.025, 0.14), (centre + latch, -0.29, 0.74), mats["handle"])
