# Bevy restoration workbench

Mode: Operate. Artifact: `rust/ecosim-bevy`. User: a player experimenting freely with ecological restoration. Desktop web canvas and native desktop; minimum intended layout 900 × 600.

Approved 2026-10-03: **B — Restoration workbench**, the middle composition in `mocks/restoration-workbench-options.png`. User confirmed that the first build matches its layout and colors with simpler terrain art. The preview's decorative woodland illustrations and leaf borders do not impose external art dependencies on this foundation.

## Direction contract

THESIS: Landscape experiments have a stable tool bench. Keep restoration and overlays in a persistent left sidebar so the map remains available while selecting an experiment.

OWN-WORLD: Extend EcoSim's existing forest green (#14291d), warm parchment (#eee4cc), brass (#c9a227), and ink (#2b2118). Visible selection, plain readable controls, restrained borders, and differentiated ecological colors.

STORY: Inspect degraded ground, select a free restoration tool, apply it to a hex, advance time, and compare its ecology. Recovery indicators guide observation without locking play or ending a session.

FIRST VIEWPORT: A ~235px parchment sidebar at left contains EcoSim, four restoration tool rows, and four overlay rows. A narrow dark-green top bar contains time/playback and global health. The hex map fills the remaining centre. A compact parchment inspector sits at lower right; status/errors stay visible without obscuring controls.

FORM: Persistent sidebar/workbench, ranked candidate 3, selected from candidates 7/3/2, local surface seed efaf9678. The user chose B. The seed service was unavailable; no challenger comparison or quality boards were supplied.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance.

## Build constraints

Use actual Bevy controls and countable procedural hex geometry. No rasterized controls or copied city-building assets. The agreed terrain simplification uses geometric vegetation/reed markers; richer terrain art remains a roadmap step. Browser keyboard focus and native mouse/keyboard play matter. Exclude UI clicks from map actions. Saves are validated before replacement and errors explain recovery.

Approval: the user chose B in the structured mockup question. Current code is built by GPT-6 Luna, with orchestration and review in the main thread. This is a shared-renderer game foundation, not a claim of pixel-identical illustrated art or a published Steam game.
