# EcoSim
<!-- impeccable:product-schema 1 -->

## Platform
web

The same Rust/Bevy game also runs as a native desktop executable intended for future Steam distribution. Browser support targets desktop browsers with WebGPU; touch and mobile support are undecided.

## Users
Players exploring ecological restoration in an open sandbox. A later management-game audience is inferred from the Cities: Skylines reference; campaign rules remain a future design decision.

## Product Purpose
Transform degraded landscapes into functioning ecosystems. The player restores habitat, water, vegetation, and ecological connections, then observes the simulation's response.

## Operating Context
Select a landscape tile, inspect its ecology, apply an intervention, and observe changes over simulated time. Pause, change speed, compare ecological overlays, and save or resume experiments.

## Capabilities and Constraints
- User-confirmed: Rust with Bevy, both browser and native desktop builds; eventual Steam distribution.
- User-confirmed: a top-down 3D landscape in the style of a landscape-management game, with animation and animals.
- User-confirmed: the first playable version is an open ecological sandbox, without a spending gate.
- User-confirmed: approve image mockups before implementing the new visible interface.
- Preserve and reuse the existing deterministic Rust simulation; presentation must not introduce ecological randomness or frame-dependent ticks.
- Existing Vue application stays usable during migration. Commercial release, Steamworks, multiplayer, modding, and city-scale performance are not established capabilities.
- Future restoration-management progression must be documented separately from the implemented sandbox.

## Brand Commitments
Existing project name: EcoSim. Existing interface uses an Art Nouveau-inspired green, parchment, and brass visual system. The Cities: Skylines reference describes landscape-management depth, not city construction or a license to reproduce its assets.

## Evidence on Hand
The repository has a deterministic Rust ecological kernel, browser adapters, ecology and genetics tests, species data, persistence, and Vue hex-map controls. Source: `rust/ecosim-core`, `src/simulation`, `src/data`, and `src/styles/ecosim-nouveau.css`. No Steam store listing, app ID, release assets, or external ecological validation is supplied.

## Product Principles
- Restore processes rather than place decorative objects.
- Let players inspect causes and consequences.
- Keep simulation behavior shared between web and desktop.
- Let an ecological collapse remain an opportunity to experiment and restore.

## Open Decisions
Supported Steam operating systems beyond the host's macOS build; campaign constraints; further visual detail beyond the original 3D asset pack; controller, touch, and accessibility targets.
