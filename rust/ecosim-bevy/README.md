# EcoSim Bevy client

The map is a real top-down Camera3d/PBR landscape. Original GLB models render
the ecological terrain, living vegetation, wetlands, fungi, and animated birds,
pollinators, and resident beaver. [ASSETS.md](ASSETS.md) documents the 19 models,
animation clips, original Blender source, and regeneration.

Keep the distribution's `assets` folder beside the executable. Native packages
resolve it independently of the working directory; browser builds include the
same model pack. No Blender installation is needed to play.

This crate is the Bevy 0.19.1 desktop and browser client for the shared deterministic restoration simulation. `ecosim-restoration` owns the sandbox state and actions; this crate renders its hex map and forwards user input. The native binary is a Steam-ready foundation. It does not include Steamworks integration or distribution configuration.

## Controls

- `Q`/`E` orbit, `Home` restores the overview, and `End` focuses the selected habitat.
- `M` toggles gentler motion. Browser reduced-motion preferences apply at startup.

- Click a hex to inspect it. The Inspect habitat button or `Esc` returns to inspection mode.
- Choose Native planting, Cleanse soil, Irrigate, or Nest box, then click a hex to apply that intervention. Keys `1` through `4` choose the tools.
- `Space` pauses or resumes. The toolbar selects `1×` or `3×`; keys `5`, `6`, and `7` select `1×`, `3×`, and `6×`. Press `.` or Advance one day to step once and pause.
- Drag with the middle mouse button to rotate and tilt the perspective camera.
- Drag with the right mouse button, or Shift + middle mouse, to pan. `W`, `A`, `S`, `D` and arrow keys also pan; the wheel smoothly zooms.
- Save and Load use the toolbar. `F5` saves and `F9` loads.
- Habitat, vitality, moisture, and pollution overlays change the map colors. Vitality, moisture, and pollution are shown on a 0–100% scale.

The simulation has no budget or terminal success state. Metrics and the site milestone describe ecological recovery while the sandbox remains open.

## Build and run

Run these commands from the repository root:

```sh
npm run dev:bevy
npm run build:bevy:native
npm run build:bevy:web
npm run preview:bevy
npm run test:bevy
```

`npm run build:bevy:native` builds the desktop binary. `npm run package:bevy:native` stages the Steam-ready binary package. `npm run build:bevy:web` builds the WebAssembly client and browser loader. The web build draws with WebGPU, which the sky and the ambient occlusion need; a browser without it gets a message instead of the game. It saves to browser local storage.

The native save defaults to the operating system's EcoSim user-data folder. Set `ECOSIM_SAVE_PATH` to use a specific file. Native saves are written through a sibling temporary file and atomic rename so an interrupted write preserves the previous save.

For a display-free simulation and save round-trip smoke run, execute `ecosim-bevy --headless-smoke`. To capture the rendered native workbench after startup, pass `--capture path/to/workbench.png`.
