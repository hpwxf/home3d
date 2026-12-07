# Lot-0c spike: Bevy against egui + an own `wgpu` renderer

Throwaway code that settles journal/D-002: the same minimal scene built twice, measured on a desktop and on the
iPad. It is a Cargo workspace of its own, outside the root one, so neither framework enters the definition of done
or CI. It is removed once D-002 is adopted; the progress file keeps the measurements.

| Crate | Content |
|---|---|
| `scene` (`spike-scene`) | what both share and test once: a synthetic two-room house, wall meshes, picking, the orbit camera, the plan view, frame statistics, the clock |
| `egui-scene` | `eframe` 0.38: side panel, the 3D view as a paint callback drawing our own `wgpu` pipeline, the plan drawn with egui's painter |
| `bevy-scene` | Bevy 0.20 + `bevy_egui` 0.43: the same panel, a perspective camera and an orthographic one looking down, each in its viewport |

Both show, in their panel: the graphics backend, the time of the first frame, the mean and 95th-percentile frame
time, a switch for continuous redraw, the walls (select, change thickness and height).

## Run

```sh
cd spikes
cargo run -p egui-scene                 # native
cargo run -p bevy-scene
./build-web.sh egui-scene               # browser build into dist/, prints the wasm size
./build-web.sh bevy-scene
python3 -m http.server 8642 --bind 0.0.0.0 --directory dist
```

Then open `http://<this machine's address>:8642/` on the iPad (same network). `build-web.sh` needs the
`wasm-bindgen` CLI at the exact version `Cargo.toml` pins.

The iPad reaches the page over plain HTTP, which Safari does not count as a secure context: WebGPU is not exposed,
and both spikes draw with WebGL2. On `localhost` a desktop browser gives egui WebGPU.

## What to try on the iPad

For each of the two links, from a cold start (close the tab, reload):

1. the time of the first frame shown in the panel, and how long the page stays blank;
2. one finger in the 3D view: orbit; two fingers: pinch to zoom, drag to pan;
3. one finger in the plan: pan; pinch: zoom around the fingers; tap a wall: it turns orange in both views;
4. drag the thickness and height sliders of the selected wall: the 3D view follows without stutter;
5. the frame time while moving, with continuous redraw on;
6. rotate the iPad: the views re-layout (side by side or stacked);
7. anything that feels wrong: text size, hit targets, Safari gestures (page zoom, back swipe) stealing a touch.
