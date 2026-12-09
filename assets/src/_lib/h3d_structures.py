"""What the garden's structures share (journal/D-004): a frame of four posts and a beam along each side, and the
roofs it carries: a single-pitch corrugated sheet (the carport), a curved glazed roof on arched rafters (the glazed
carport), a tiled gable roof (the pergola). Metres, z up, centred on x = y = 0, the front facing -y.
"""

import math

from h3d_assets import box, cylinder, high, profile

POST = 0.12  # a post's side
BEAM = 0.15  # a beam's height


def frame(width, depth, height, fall, mat):
    """Four posts at the corners of `width` by `depth`, their outer faces on its edges, and a beam along each side
    (along y) on top of them, its top `height` high at the front and `fall` lower at the back."""
    for i, x in enumerate((-width / 2 + POST / 2, width / 2 - POST / 2)):
        for j, y in enumerate((-depth / 2 + POST / 2, depth / 2 - POST / 2)):
            tall = height - BEAM - (fall if j else 0.0)
            box(f"post_{i}_{j}", (POST, POST, tall), (x, y, tall / 2), mat)
        beam = box(f"beam_{i}", (POST, depth, BEAM), (x, 0.0, height - BEAM / 2 - fall / 2), mat)
        beam.rotation_euler = (-math.atan2(fall, depth), 0.0, 0.0)


def corrugated_roof(width, depth, height, fall, mat):
    """A sheet over the frame, 15 cm past it all round, falling `fall` to its back, ribbed along its slope."""
    slope = -math.atan2(fall, depth)
    roof = box("roof", (width + 0.3, depth + 0.3, 0.03), (0.0, 0.0, height + 0.015 - fall / 2), mat)
    roof.rotation_euler = (slope, 0.0, 0.0)
    ribs = int((width + 0.3) / 0.25)
    for k in range(ribs):
        x = -(ribs - 1) * 0.25 / 2 + k * 0.25
        rib = box(f"roof_rib_{k}", (0.04, depth + 0.3, 0.02), (x, 0.0, height + 0.04 - fall / 2), mat)
        rib.rotation_euler = (slope, 0.0, 0.0)


def _arc(span, rise, base, offset, segments):
    """The (x, z) points of a circle's arc across `span` (centred on x = 0), rising `rise` over its ends at `base`,
    moved `offset` along its normal (outwards when positive)."""
    radius = (rise * rise + span * span / 4) / (2 * rise)
    centre = base + rise - radius
    half = math.asin(span / 2 / radius)
    points = []
    for k in range(segments + 1):
        angle = -half + 2 * half * k / segments
        points.append(((radius + offset) * math.sin(angle), centre + (radius + offset) * math.cos(angle)))
    return points


def _band(name, span, rise, base, below, above, length, centre_y, mat):
    """A curved band along the arc: from `below` under it to `above` over it, `length` along y around `centre_y`."""
    segments = 24 if high() else 10
    outer = _arc(span, rise, base, above, segments)
    inner = _arc(span, rise, base, -below, segments)
    return profile(name, outer + inner[::-1], length, mat, centre_y=centre_y)


def arched_glass_roof(width, depth, height, rise, frame_mat, glass):
    """Arched rafters across the frame's beams, about a metre apart, `rise` high over their ends, and a sheet of
    glass bent over them, 10 cm past the frame at either end and either side."""
    span = width + 0.2
    rafters = max(2, round(depth / 1.1) + 1)
    for k in range(rafters):
        y = -depth / 2 + 0.04 + k * (depth - 0.08) / (rafters - 1)
        _band(f"rafter_{k}", span, rise, height, 0.08, 0.0, 0.06, y, frame_mat)
    _band("glass", span, rise, height, 0.0, 0.012, depth + 0.2, 0.0, glass)


def tiled_gable_roof(width, depth, height, pitch, wood, tiles):
    """A gable roof over the frame, its ridge along y: tie beams across the front and the back, a post under the
    ridge on each, rafters on the side beams, and courses of tiles on both slopes, `pitch` radians, past the frame by
    30 cm at the eaves and 25 cm at the gables; a ridge tile on top."""
    eaves, gable, tile = 0.3, 0.25, 0.025
    length = depth + 2 * gable
    run = width / 2 + eaves  # from the eaves to the ridge, across
    # The rafters' tops: on the side beams' outer edges, rising to the ridge.
    top = height + (width / 2) * math.tan(pitch)
    for j, y in enumerate((-depth / 2 + POST / 2, depth / 2 - POST / 2)):
        box(f"tie_{j}", (width - 2 * POST, POST, BEAM), (0.0, y, height - BEAM / 2), wood)
        box(f"king_{j}", (0.1, 0.1, top - 0.18 - height), (0.0, y, (top - 0.18 + height) / 2), wood)
    box("ridge", (0.08, length, 0.18), (0.0, 0.0, top - 0.09), wood)
    slope = run / math.cos(pitch)
    rafters = max(2, round(depth / 0.6) + 1)
    for side in (-1, 1):
        # Along the slope, from the eaves (s = 0) up to the ridge.
        def at(s, lift, side=side):
            return (side * (run - s * math.cos(pitch)) + side * lift * math.sin(pitch),
                    height - eaves * math.tan(pitch) + s * math.sin(pitch) + lift * math.cos(pitch))

        for k in range(rafters):
            y = -depth / 2 + 0.03 + k * (depth - 0.06) / (rafters - 1)
            x, z = at(slope / 2, -0.06)
            rafter = box(f"rafter_{side}_{k}", (slope, 0.06, 0.12), (x, y, z), wood)
            rafter.rotation_euler = (0.0, side * pitch, 0.0)
        # Courses of tiles, each resting on the one below, a little flatter than the slope so that its lower edge
        # stands proud of it, its upper edge tucked under the one above.
        courses = max(2, math.ceil(slope / 0.3))
        step = slope / courses
        tilt = math.atan2(tile, step)
        for k in range(courses):
            x, z = at((k + 0.5) * step, tile)
            course = box(f"tiles_{side}_{k}", (step + 0.03, length, tile), (x, 0.0, z), tiles)
            course.rotation_euler = (0.0, side * (pitch - tilt), 0.0)
    cylinder("tiles_ridge", 0.08, length, (0.0, length / 2, top + 2 * tile), tiles, vertices=12, axis="y")
