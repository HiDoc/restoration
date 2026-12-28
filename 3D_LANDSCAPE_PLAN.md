# Top-down 3D ecological landscape

The active goal is a complete top-down 3D presentation in the style of a landscape
management game, with all required assets, animation, and animals. This replaces
the flat map; it does not redefine the goal as another renderer scaffold.

## Required outcome

- A real Bevy Camera3d scene with terrain relief, sunlight, shadows, water,
  vegetation, and recognizable wildlife. Keep the approved restoration workbench.
- Original authored GLB models for trees, shrubs, meadow plants, reeds, rocks,
  deadwood, fungi, nest boxes, and the animals represented by the ecology.
- Actual animal animation clips and visible movement; wind and water animation.
- Plants, habitat condition, and animal populations projected from the Rust
  ecological world. Presentation animation must not change ecological randomness.
- Correct 3D picking, pan/zoom/orbit, overlays, inspection, and restoration actions.
- Every runtime asset copied into both the web build and native Steam package;
  the native package must run from another working directory.
- Verification of loaded models, animation playback, visible animals, input,
  persistence, and rendered native/browser views. Preserve existing tests.

## Work allocation

GPT-6 Luna builds the original Blender asset pack, the Bevy 3D renderer, and the
ecological visual snapshots. Orchestration integrates the workbench, build and
packaging scripts, asset checks, and runtime verification.

The existing green/parchment/brass UI stays in place. An actual asset-based
landscape preview is presented before integrating the visible 3D map. The
workbench composition remains the approved B layout; the current goal explicitly
requests its new 3D landscape. Optional foliage-detail preferences can refine the
art while implementation continues. Terrain is a landscape with modest
relief rather than tall separated hex pillars. The hex grid remains the simulation
coordinate system and a selection aid.

## Completion evidence

Asset integrity checks must inspect GLB meshes/materials/animations and external
references. Runtime checks must prove that the packaged models loaded, animation
players are running, ecology-backed animals are present, and rendered images
actually show the 3D landscape. A headless ecology test alone cannot prove this
goal. Native and web rendered tests must exercise the new ray picking and camera,
plus the existing restoration and save/load controls.

Until all of the above is implemented and verified, keep the goal active.

## Verified delivery — 2026-10-03

The full requested 3D presentation is implemented. The native package was launched
from `/private/tmp`, loaded all 19 packaged models, and produced both overview and
detail captures. Its detail audit reported 55 visible animal representatives and
55 active imported animation players across blue tit, reed warbler, meadow brown,
red mason bee, and the single resident beaver. The counts reflect that captured
state; populations and representative counts change with the simulation.

The latest web playtest loaded all 19 models and all 61 terrain cells, confirmed
live tree/meadow instances and advancing imported clips for each resident species,
and passed inspection, restoration, focus/orbit ray picking, exact save/load,
malformed-save preservation, paused single-day stepping, sidebar scrolling, motion
toggle, and initial browser reduced-motion preference. The runtime error list was
empty. Tests also verified that the one ecological beaver is represented once.

`npm run check:assets`, native and WASM Clippy with warnings denied, nine
restoration tests, five Bevy tests, and the headless deterministic continuation
smoke pass. Native and browser release builds and complete asset packaging pass.
The source Blender library and deterministic generator are included, so the assets
can be edited or regenerated without downloaded model dependencies.

Runtime evidence is under `.impeccable/review/`: `native-3d.png`,
`native-3d-detail.png` and its `.scene.json` audit, web overview/detail/small/scrolled
captures, and `3d-browser-report.json`. Asset descriptions and animation channels
are in `rust/ecosim-bevy/ASSETS.md`; the current visual system is in `DESIGN.md`.

The final read-only review returned **ship** against the full 3D asset, animation,
and animal objective, with no remaining material fixes.

## Perspective camera refinement — 2026-10-04

The camera now uses an explicit 50-degree perspective lens, an angled overview,
and smooth orbit, tilt, pan, and zoom. Middle mouse drag rotates and tilts;
right drag or Shift + middle drag pans; the wheel zooms. Home, End, WASD/arrows,
and Q/E remain available. Pitch and zoom are bounded, and camera gestures are
captured when they begin over the landscape without applying restoration tools.

Rendered native/browser verification passed mouse orbit and tilt, both pan
gestures, zoom, UI gesture exclusion, capture across panels, unchanged ecological
state during camera gestures, and restoration ray picking after mouse rotation.
The report is `.impeccable/review/camera-controls-report.json`; captures include
`camera-native-perspective.png`, `camera-mouse-orbit.png`, and
`camera-small-desktop.png`. Rust checks, nine domain tests, ten Bevy tests, and
the existing 219-test suite pass. The legacy simulation, standalone restoration,
and Bevy build graphs have isolated outputs to prevent cached-library collisions.
