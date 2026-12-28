# EcoSim: restoration sandbox in Rust and Bevy

This guide translates the existing ecological sandbox into a landscape-management
game inspired by the spatial decisions and simulation depth of Cities: Skylines.
The player restores ecological processes: native succession, water retention,
clean soil, connected habitat, and resilient species communities. There are no
roads, zoning, or city-building requirements.

The first version is an **open ecological sandbox**, as requested on 2026-10-03.
Interventions are free. Recovery indicators suggest experiments; they do not
lock tools, end the session, or turn an ecological collapse into a loss screen.
Web and desktop share one Rust simulation and one Bevy client.

## What the repository already provides

| Existing code/data | Reuse in the new game |
| --- | --- |
| `rust/ecosim-core` | Authoritative seeded ecology, whole-day ticks, hydrology, vegetation, genetics, dispersal, fauna, fungi, management, command scheduling, validated state import |
| `src/database/catalogue.json` | The same real-species catalogue used by the legacy application; compile into Rust rather than require SQLite at runtime |
| `src/game/sites.ts`, `lacks.ts`, `conflicts.ts` | Reference for site recovery, missing habitat, interventions, and understandable ecological consequences |
| `src/game/knowledge.ts`, `codex.ts`, `journal.ts`, `siteEnding.ts` | Reference for observation, discovery, persistent ecological history, and restoration narratives |
| `src/simulation/rust/SimulationRuntime.ts` | Keep the existing Vue/WebAssembly interface working throughout migration |
| `src/styles/ecosim-nouveau.css` and Nouveau art | Existing green/parchment/brass identity; mockups guide the Bevy extension |
| Rust tests and `src/tests` | Regression coverage for shared ecology and the existing browser client |

Do not execute the old TypeScript ecological systems alongside Rust. The Bevy
ECS is for presentation, controls, and scheduling. The core's ordered component
stores remain authoritative. Moving them into Bevy would be a separate, measured
engine migration, not a prerequisite for adopting Bevy.

## Architecture

```text
existing Vue browser UI ── raw WASM ABI ──┐
                                        ├── ecosim-core (ecology)
Bevy web / native ── ecosim-restoration ──┘
                         │
                  scenario, player tools,
                  recovery metrics, saves
```

`rust/ecosim-restoration` owns the new sandbox session and scenario. It exposes
typed tile views and submits the existing ecological commands; it contains no
graphics or browser APIs. `rust/ecosim-bevy` owns a selectable hex landscape,
camera, overlays, time controls, inspector, and platform storage.

Keep the crates independently buildable. The existing `ecosim-core/Cargo.lock`
and npm Rust build remain intact. Each new application crate has its own lock
file. Use `rust/target` as the shared build output directory.

The legacy WASM build uses `rust/target/simulation`, and standalone restoration
checks/tests use `rust/target/restoration`. Bevy uses `rust/target` directly.
These separate build graphs prevent the simulation's `cdylib`/`rlib` outputs
from overwriting Bevy's dependency artifacts. CI's standalone core tests use
`rust/target/core-tests` for the same reason.

### Simulation and persistence rules

- One simulated day is one core tick. Playback speed changes ticks per real
  second, never the ecological step size. Paused time does not accumulate
  deferred ecological ticks.
- Commands have stable ordering and run through the same core on both targets.
- Render entities project state; changing mesh colors must not mutate ecology.
- The core uses odd-row offset coordinates; Bevy uses axial coordinates. For
  this radius-four site, `y = r + 4`, `x = q + floor(y / 2) + 2`; the inverse is
  `r = y - 4`, `q = x - floor(y / 2) - 2`. Keep IDs axial and test adjacency
  against the exported `ecosim_core::hex_neighbours` before adding spatial tools.
- A save contains the entire core world, random state, elapsed time, queued
  commands, inventory, and a recognized scenario/version envelope.
- Loading validates a replacement session before it replaces the active world.
- Browser saves use localStorage. Desktop saves use the user's OS data directory;
  `ECOSIM_SAVE_PATH` allows an explicit file override.
- The new sandbox envelope does not claim compatibility with the Vue game's
  `ecosim-game-v2` envelope. Keep those saves separate until a real migration
  preserves the additional research, profile, and journal state.

## Implementation plan for this delivery

| Step | Concrete output | Acceptance |
| --- | --- | --- |
| 1. Scenario boundary | Pure Rust restoration Session wrapping the existing World | Repeatable 61-tile start; tools change authoritative ecology; unlimited sandbox experiments |
| 2. Shared Bevy client | Native executable and browser canvas use the same client | Map selection, camera, ecological overlays, pause/speed, tools and inspection work together |
| 3. Continuation | Versioned domain saves plus native/browser storage adapters | Exact continuation after save/load; malformed saves return actionable errors |
| 4. Distribution foundation | Native/web build scripts, web loader, native package layout, CI | Native compile and headless smoke; wasm compile and binding generation; per-OS CI recipes |
| 5. Verification and handoff | Commands, controls, review evidence, tracked guide | Rust checks and existing npm checks run; limitations reported honestly |

The scope above is the executable implementation plan. The following milestones
are a development roadmap for reaching landscape-management depth; they are not
claims that a commercial-scale game is already implemented.

### Delivery status — 2026-10-03

All five delivery steps are implemented. The approved **B — Restoration
workbench** runs on native macOS and in a desktop browser, including a scrollable
900 × 600 layout. The scene has 61 selectable habitats, four free interventions,
four overlays, camera controls, live inspection, optional recovery guidance,
fixed-day playback, and validated saves. Inspection does not mutate ecology.

Verified: native release/package, browser release and JavaScript bindings,
seven restoration tests, two Bevy tests, native headless intervention/save
continuation, Rust formatting and Clippy for native and WASM, and 219 existing
Vue tests plus lint/typecheck/build. The existing core's 62 tests also passed.
Rendered native capture and browser interaction checks passed, including Save
and Load buttons, UI pointer exclusion, exact saved-state restoration, paused
single-day steps, malformed-save rejection, and sidebar scrolling. The final
read-only interface review returned **ship** for this first playable foundation.

Generated local outputs: `dist/bevy-web/` and
`dist/bevy-native/aarch64-apple-darwin/`. Windows and Linux build recipes are
configured in `.github/workflows/bevy.yml`; those CI jobs have not been run in
this local session. No Steam upload, signing, store publication, city-scale
benchmark, or final illustrated terrain is claimed. The roadmapped management
depth below remains future development.

## Roadmap: turn ecological experiments into landscape management

### Milestone 1 — Spatial restoration planning

Replace single-cell repetition with a brush, lasso, and project footprint.
Preview affected habitat, seeds/species, intervention intensity, and likely
tradeoffs before applying. Preserve direct sandbox actions. A project records
the exact ordered commands and tick for replay, and shows before/after surveys.

Port the useful parts of `src/game/lacks.ts` and `conflicts.ts` as pure domain
queries: dry soil, pollution, excessive shade, scrub encroachment, and dominance.
Name the ecological cause and offer a tool, instead of displaying only a health
score. Test spatial boundaries and deterministic area operations.

### Milestone 2 — Water and connectivity as the landscape's infrastructure

Expose the core's existing height, water table, saturation, downstream flow,
pollinator movement, and seed dispersal. Explain adjacency and movement barriers
visually. Restore wetlands, reconnect riparian strips, establish hedgerows, and
manage water retention as connected processes.

Before adding any dam or excavation tool, model its ecological consequences in
the core and provide a preview. A planted corridor must change actual movement
or resource availability, rather than only an overlay score. Validate wet and
dry boundary cases and a reproducible corridor scenario.

### Milestone 3 — Living succession and stewardship

Add multiple site presets from the existing meadow, woodland, wetland, and chalk
designs. Support pioneer → pollinator → bird → resilient mosaic indicators.
Port existing hay cutting, coppicing, nest boxes, beaver effects, and rare events
through command-driven tools. Restoration can regress after drought or loss of
habitat; explain the cause and preserve free recovery experiments.

Species choice matters: nectar season, host plants, shade tolerance, hydrology,
genetics, and fungi must feed the existing ecology. Keep one catalogue. Extend
its generator when new traits are needed; never introduce an unrelated list of
decorative species in the Bevy client.

### Milestone 4 — Observation, history, and regional learning

Port the knowledge/Codex/journal reducers and cause text deliberately. Keep
ecological truth separate from what the player has observed. Show a seasonal
digest, named population changes, and the history of each restoration project.
Add comparison surveys and data overlays whose legends state their units.

Genetic crossing, tagged individuals, and seed selection already exist in the
repository. Integrate them after the basic inspection and tool workflow is
clear. Keep discoveries and names in the same save transaction as ecology.

### Milestone 5 — Landscape scale

Benchmark 61, 256, 1,024, and 4,096 cells with the same seed and fixed tick count.
Record ecological tick time, projection time, entity count, frame time, memory,
and save size. Set target budgets on actual supported hardware before claiming
a maximum map size or frame rate.

Start with changed-cell projections, reused mesh/material handles, view culling,
and a render refresh slower than camera/input. Avoid spawning one render entity
for every seed. Only then consider independent region scheduling, simulation
workers, or hierarchical habitat. Any regional optimization must preserve the
documented diffusion, species movement, and deterministic ordering contract.

WebGPU in browsers and native GPUs have different limits; set browser population/map caps
from measurements. This roadmap does not assume the current 61-cell slice has
already proved city-scale performance.

### Milestone 6 — Optional management campaign

Keep sandbox available. If a campaign is desired, introduce restoration grants,
crew availability, seed supply, project time, monitoring evidence, and upkeep.
Make restored ecological function the source of progression. Avoid making
currency a substitute for understanding why a landscape recovers.

Define whether a contract asks for wetland area, seasonal floral continuity,
cleaner water, or habitat connectivity. Use measured indicators and multi-season
stability, with a clear baseline and named failure causes. This campaign mode is
a future product decision; it is not imposed on the requested open sandbox.

## 3D landscape and asset pipeline

The flat presentation has been replaced with a real Camera3d/PBR landscape.
Living plants select tree, shrub, grass, and flower models from their species
profiles; wetland water, reeds, deadwood, fungi, and nest boxes follow ecological
state. Wildlife uses the core's bird/pollinator abundance and its single resident
beaver. Visual representatives do not create extra ecological organisms.

`assets/landscape/` contains 19 original GLB models and a Blender source library.
The generator and provenance are documented in `rust/ecosim-bevy/ASSETS.md`.
Bird, bee, and butterfly clips animate independent wings; the beaver clip animates
the body and legs, and the duck model supplies a swimming clip for appropriate
future fauna. The renderer also supplies wind, water motion, and bounded movement
within habitats. Pause stops animal playback; M and browser reduced-motion
preferences reduce decorative movement without changing the ecology.

`npm run check:assets` checks actual GLB headers, scene geometry, normals, PBR
materials, embedded dependencies, animation channels, and nonconstant keyframes.
Native packaging and browser builds copy the full runtime model pack and notices.
Keep the native package's `assets` directory beside its executable; the game
resolves it independently of the launch working directory. No Blender installation
is required to play or build from the committed GLBs.

Rendering tests must inspect the live scene audit and images, not just the source
files: loaded model count, instantiated vegetation, visible wildlife, and actual
playing animation clips. Camera ray picking intersects the same raised terrain
mesh that is drawn. Read-only browser `ecosim:scene-report` events and native
capture `.scene.json` sidecars provide projected habitat/animal positions for
verification. They are developer diagnostics, not controls or ecological state.

Home returns to the overview; End focuses the selected habitat; Q/E orbit.
The existing camera pan, wheel zoom, tool selection, overlays, and persistence
commands remain available. The first scene waits for its required models before
ecological time starts; valid empty-fauna saves can still start and recover.

## Bevy build and play commands

```sh
npm run dev:bevy             # native debug application
npm run build:bevy:native    # release executable for the current host
npm run build:bevy:web       # release wasm + web bindings + browser loader
npm run preview:bevy        # serve the browser build at localhost:3001
npm run package:bevy:native # collect the release executable into a package folder
npm run test:bevy            # pure domain tests + headless game smoke
npm run check:bevy           # formatting and Clippy for both new crates
```

Use Rust 1.98.1 or newer for the pinned Bevy version, Node.js 22.12+, and
`rustup target add wasm32-unknown-unknown`. The browser build requires the
`wasm-bindgen` CLI version matching the checked-in application lock file.
The script prints the required installation command if it is absent/mismatched;
it does not silently install a global tool.

The Vue application keeps its existing `npm run dev`, `npm run build`, and
`npm test` paths. New generated distribution output lives under `dist/bevy-web`
and `dist/bevy-native/<host>`.

Controls: start in inspection mode; choose a restoration tool, then click a hex
to apply it. Esc returns to inspection. Space pauses/resumes, 1–4 select tools,
5/6/7 select 1×/3×/6× time, and `.` advances one day while paused. WASD/arrows
and right drag or Shift + middle drag pan. Middle drag rotates and tilts the
perspective camera; the wheel zooms over the landscape and scrolls the
workbench over the sidebar. Save/Load buttons and F5/F9 persist the session.
Browser game keys prevent their normal reload/scroll behavior while the canvas
has focus.

## Steam desktop distribution

The desktop package is an ordinary native executable that Steam can launch.
Steamworks is not required to run the sandbox. Build each desktop platform on
its own CI runner: Windows produces an `.exe`, macOS a native executable, and
Linux an ELF executable. A macOS executable is not a Windows or Linux build.

Before an actual Steam release:

1. Obtain the app ID and configure OS-specific depots and launch options.
2. Choose supported architectures, system requirements, and minimum graphics
   capability from real playtests. Linux builds must meet the chosen runtime's
   glibc requirements; do not assume an arbitrary CI runner proves this.
3. Add signed macOS app bundles/notarization and Windows signing as appropriate.
4. Configure Steam Cloud against the native save path only after save
   compatibility and conflict behavior are defined.
5. Add Steamworks achievements/overlay/controller support only when required;
   keep SDK credentials and binaries out of this repository until authorized.
6. Verify install/launch/save/load on clean machines and Steam Deck where
   supported; supply store media, notices, license audit, and release settings.
7. Upload with SteamPipe using account-provided settings and explicit release
   authorization. This delivery neither uploads to Steam nor publishes a store.

## Verification

Run the new Rust checks/tests and the existing core tests. Compile native and
WASM; generate the browser JavaScript bindings. Run the native headless smoke
with no GPU to prove real intervention, ecological advance, and save
continuation. This supplements rather than replaces a rendered playtest.

Run `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` to protect
the existing Vue application. Visual verification covers map selection, camera
bounds, overlays/legends, UI pointer exclusion, pause/manual stepping, save/load,
errors, and a narrow desktop browser viewport. Report unavailable graphical
checks, existing baseline failures, and cross-platform CI not yet run.
