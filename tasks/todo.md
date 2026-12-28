# EcoSim: from ecological dashboard to cozy discovery game

Goal: the player tends a living terrarium whose rules they learn over time. Rust stays the source of truth.
Vue shows consequences first and numbers last. A Codex connects the two by recording what the player has
actually witnessed.

Core loop: **Explore → Discover → Collect → Plant → Observe → Hybridize → Restore → (new areas/species)**

---

## 0. Current state (audited 2026-09-23)

| Design need | What exists | Gap |
|---|---|---|
| Rich plant traits | SQLite `vegetal_species`: 12 real plants with flowering season, pollination type, nitrogen fixation, allelopathy, drought/cold/pollution tolerance, fruit season | Runtime ignores it. `SpeciesRegistry.ts` hard-codes 8 species (`healing_fern`, `ancient_sentinel`, …) and Rust `SpeciesDefinition` carries ~15 fields |
| Birds | SQLite `bird_species`: 12 birds with diet, migration, breeding season, dispersal/pollination effectiveness | Rust fakes birds as 3 fixed densities per hex (`swift`/`robin`/`owl` from canopy × vitality) in `systems.rs` `ecosystem_system` |
| Pollinators | A `pollinatorDensity` scalar per hex, diffused | No species, no requirements (nectar, host plants, larvae) |
| Interactions | SQLite `species_interactions`: pollination + seed-dispersal pairs with strengths | Not loaded; nothing observes or records them |
| Genetics | Rust `inherit_genetics`: 7 traits, single-parent mutation drift, generation counter | No two-parent crossing, no pedigree, no individual identity |
| Hybridization | TS `HybridizationSystem` (767 lines) attached to `VegetationSystem` | `VegetationSystem` is no longer imported. In Rust, "hybrids" are temporary effect residues (`hybridId`, `duration`, `strength`), not new species |
| Discovery | `ResearchSystem` + field guide + discovery modal; traits unlock at 10/25/50/100 observations | Discovery tracks plants only, and "observation" is a counter, not an event the player sees |
| Selection | Year-end "Top performing specimens" seed selection | Only once a year; the population's trait shift is never shown |
| Time | 1 tick = 1 day, 90-day seasons; ×speed and step-one-day | No "advance a week/season then pause and summarize" |
| Collapse | Pause + "All species collapsed" + Restart/Load | Framed as failure; no cause attribution |
| Economy | Resource points for interventions, time-limited scenarios with point rewards | Pressure mechanics that work against cozy |
| Dead code | TS `VegetationSystem`, `WeatherSystem`, `HydrologySystem`, `CanopySystem`, `PollinatorSystem`, `InteractionsSystem` | Not imported by the engine; kept alive only by tests |
| Test harness | 94 failing tests | Test env lacks `localStorage` and loads WASM through a non-`file:` URL (`src/tests/setupSimulationRuntime.ts`) |

## 1. Architecture rules for the redesign

1. **Truth vs knowledge.** Rust owns what *is* (organisms, fauna, genetics, interactions happening). A new TS
   `KnowledgeStore` owns what the *player has witnessed*. The UI renders knowledge, never raw truth, except in
   an explicit "Inspect" panel. `???` in the Codex is simply the absence of a knowledge record.
2. **Rust emits typed ecological events**; TS reduces them into knowledge and narrative. Proposed event kinds:
   `FirstSighting`, `InteractionObserved`, `Flowering`, `SeedsRipe`, `HybridGerminated`, `ArrivedInHex`,
   `LeftHex`, `EcosystemShift`, `RareEvent`. Events carry ids and causes only; wording lives in TS.
3. **All new randomness goes through the Rust seeded RNG.** Knowledge and inventory are saved in the same
   snapshot as `rustState`, so saves replay deterministically.
4. **One species catalogue.** Generate a JSON catalogue from the SQLite seed data at build time; both
   the Rust definitions and the TS Codex read it. No second hand-written list.
5. **Delete, don't wrap.** Remove the dead TS systems once their useful logic has been ported to Rust.

## 2. Decisions (settled 2026-09-23: all three recommendations accepted)

- [x] **D1 Species names.** Real European species from SQLite (Red Fescue, Hawthorn, Blackbird), the current
      invented ones (Healing Fern, Ancient Sentinel), or the whimsical names in the brief (Moon Clover,
      Cloudwing Butterfly)?
      *Recommendation:* real species for wild organisms (this keeps the "scientific accuracy" pillar), with
      generated evocative names for player-bred hybrids only ("Silver Thyme").
- [x] **D2 Economy.** Keep resource points and time-limited scenarios?
      *Recommendation:* replace points with a seed inventory, turn scenarios into untimed "restoration sites",
      and drop the countdowns.
- [x] **D3 Slicing.** Build breadth phase by phase, or build one thin vertical slice of the whole loop first?
      *Recommendation:* vertical slice first (Milestone A). It proves the loop is fun before investing in
      breadth.

---

## Backlog

Milestones A to H are finished: `tasks/archive/2026-12-28-todo.md`.

- [ ] Follow-ups noted in Milestone B; check that each is still open before starting it:
  - goals are per world and generic; a profile reset ("new journey") has no button;
  - the moisture overlay does not distinguish ponds;
  - alder fixes nitrogen but does not enrich the soil;
  - the map does not show which hexes are cut off; a hint on the hex card ("no way in for butterflies") would help;
  - a water or soil mystery, and clues that wait for a season unsolved;
  - the ancient seed could favour the site's own flora.
- [ ] The calm view squashes the pointed hexes into wide boxes and cuts their corners (seen 2026-12-28, older).
- [ ] `@import "tailwindcss/preflight"` in `style.css` is in no layer, so it removes borders and padding set in
      `@layer components` (the gold rim of the map markers, for one). Fixing it will shift the whole interface.
- [ ] `SimulationView.vue` has 498 lines; split it before the next change to it.
- [ ] 3D game: the text in its buttons sits too high (seen 2026-12-28).
- [ ] 3D game: try the new look in Safari and Firefox, on a slower computer, and on Windows and Linux.
- [ ] 3D game: soften the hard colour edges between hexes.
- [ ] 3D game: `app.rs` has 1,467 lines; split it before the next change to it.

**Further activities (ideas).**
Quadrat survey, bird watching, track identification, flower observation, seed dispersal watching, rain
observation, canopy light survey, pollinator count, propagation, transplanting, pruning, deadwood placement,
pond shaping (would give Wet Hollow a water mystery the player can solve), stone arrangement, nest box, insect
hotel, compost observation, root inspection, pollen microscopy, seed sorting, reciprocal transplant, map
sketching, night survey (needs nocturnal species), seasonal comparison. Name a hybrid exists since A6.

---

## Order and sizing

| Step | Layer | Size | Depends on |
|---|---|---|---|
| A0 foundations | build, Rust, tests | M | – |
| A1 time + seasons | Rust + Vue | M | A0 |
| A2 fauna + interactions | Rust | L | A0 |
| A3 consequence-first UI | Vue | M | A2 |
| A4 knowledge + Codex | TS + Vue | L | A2 |
| A5 collect/plant | Rust + Vue | M | A1 |
| A6 hybridization | Rust + Vue | L | A4, A5 |
| B | all | XL | A |
| C0 foundations | Rust + TS | M | B |
| C1 individuals | Rust + Vue | M | C0 |
| C2 seed collecting + adaptation | Rust + Vue | M | C1 |
| C3 hybrid notebook | Vue | S | C2 |
| C4 measuring | Rust + Vue | M | C0 |
| C5 watching | Vue | M | C0 |
| C6 common garden | Vue | S | C1, C2 |
| C7 fungi | data + Rust + Vue | L | C0 |
| C8 workflow copy | Vue | S | – |

A1 and A2 can run in parallel after A0; so can A3 and A5.

## Risks

- **Performance:** fauna populations per hex per species add work each tick. Budget for this in A2 with the
  existing `estimatedChunkMs` metric; keep fauna per hex, not per individual.
- **Save compatibility:** new Rust components change `rustState`. Version the snapshot and drop old saves;
  migration isn't worth it at this stage.
- **Balance:** emergent arrival can feel random. Mitigate with the digest's explanations ("Bees need flowers
  in bloom nearby") and deterministic seeds for tuning.

## Review

_To be filled in after Milestone A._

### 2026-10-01: open items closed
Every open item is done or settled; notes sit with each item. Code changes: raw `WorldChunk` and `shallowRef`
engine refs; "ripening"/"seed ripe" on the hex card, with Collect only when something is ripe; reward toasts kept
through bursts; every animal drawn once before any twice; stained-glass butterfly, hoverfly and moth sprites;
the Codex graph grouped by kind with plants beside their animals; trait spread for species not yet recorded.
Measured, no change: pollinator spread, and the woodland's lack of pollinators until insect-pollinated flowers are
sown. Checks: 206 tests, both type checks, balance 10/10, browser (ripening at weeks 6 and 13, sprites on the map).
