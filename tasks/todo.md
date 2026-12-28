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

## Milestone A: vertical slice (one meadow, one season cycle)

Scope: 4 plants, 1 butterfly, 1 bee, 1 bird, 1 possible hybrid. A player should be able to plant, advance
time, see butterflies arrive, discover an interaction, collect seeds in autumn, cross two plants and name the
resulting hybrid. All of it on one map.

### A0. Foundations
- [x] Fix the test harness: in-memory `localStorage` and a root-relative WASM path in
      `src/tests/setupSimulationRuntime.ts`. Also fixed the drift the harness had been hiding: five files built the
      engine with a config shape that never existed; the tutorial test spun forever on a nonexistent API
      (`trigger.type`); the store tests called `engine.step()` and planted a species that doesn't exist.
      Baseline went from 120 failed / 204 passed to **56 failed / 267 passed**, with 0 harness-caused failures.
- [x] The two 1000-run balance analyses are opt-in (`*.balance.ts`, `npm run test:balance`).
- [x] Tutorial store is synchronous (no `setTimeout` pacing), tracks `currentStepIndex`, exposes `tutorialActive`.
- [x] `npm run build:catalogue` → `src/database/catalogue.json` (12 plants, 12 birds, 4 pollinators, 30 interactions),
      built by `src/database/buildCatalogue.ts`. `catalogue.spec.ts` fails if the JSON is stale or links an
      unknown species. Plants carry `ecology` (flowering/fruiting seasons incl. ranges, nitrogen fixation,
      allelopathy); nectar, fruit and larval-host links stay in `interactions`. Adapter lifespan now in days.
- [x] `pollinator_species` table (Buff-tailed Bumblebee, Red Mason Bee, Common Blue, Marmalade Hoverfly) and
      `pollinator` / `larval_host` interaction types. Removed bird "pollination" rows that were wrong
      (goldfinches eat seeds) and made the wood pigeon an acorn predator; White Clover flowers late spring–summer.
- [x] ~~Extend Rust `SpeciesDefinition` now~~ → moved into A1/A2, where the fields are first used.
- [x] Deleted the dead TS systems (Vegetation, Weather, Hydrology, Canopy, Pollinator, Interactions, Birds,
      BirdMapping, EngineWithDatabase), 23 unreachable old-layout components, `ComponentShowcase.vue`,
      `SqliteSimDB.ts`, `core/types.ts`, `utils/dropdown.ts` and the 13 tests that only tested them
      (8,867 lines). Rewrote the mixed tests (`simulation.e2e`, `cross_chunk_dispersal`,
      `engine_year_end_selection`, `vegetation_master_genome_germination`, `balance_analysis`) against the
      engine; the dispersal test was checked to fail when no seed crosses. Vegetative spread is lost for now and
      is ported to Rust in A2 (git history has the TS version).
- [x] `research_ui` tests: mount with the test's own Pinia, bind `wrapper`, find buttons by label, drop the
      deleted `ResearchPanel` tests. 15/15.

#### Remaining failures (23 of 263), by cause
| Cause | Tests | Action |
|---|---|---|
| Points/cooldown flows, `remainingCooldown` API drift | 8 | Rewrite with the seed economy in A5 |
| Research observation counts (4 vs 1, 20 vs 5) | 5 | Superseded by the KnowledgeStore in A4 |
| Year-end modal copy ("Average Vitality", "Select Best Specimen", "Excellent"), spy/count (2) | 5 | Update with the year-end redesign |
| Gameplay goal counts (2), diffusion threshold, intervention on chunk, death cause event | 5 | Triage next |

### A0.5. Engine speed (approved: fix before A1)
Measured on a 3×3 world after population saturates (576 organisms, 1,152 seeds): **~33 ms/tick**. The game's
6×6 world is ~4× that (~130 ms/tick), slower than the default 100 ms tick, and a 90-tick "Season" advance would
freeze for ~12 s. Rust's ecology plus serialization is ~6 ms; the rest is the full-world JSON round trip:

| Phase per tick | ms | Why |
|---|---|---|
| `syncRuntime` signature | ~10 | `JSON.stringify` of every chunk, only to detect edits made through the projection |
| Request encode/decode | ~8 | 2.7 MB snapshot back to JS every tick |
| `applyRuntimeResponse` | ~10 | Rebuild every chunk projection every tick |

- [x] **Lazy projection:** Rust `step { snapshot: false }` returns only tick, time and events
      (`StepResponse`, Rust test `step_without_snapshot_reports_time_and_events_only`). The engine keeps its
      WorldChunk mirror in `projection` and refreshes it on first read after a step.
- [x] **No per-tick signature:** edits are detected only for callers that took mutable chunks
      (`getChunk`/`getAllChunks`/`getChunksInArea`/`getChunksMap`), which switches the engine to its edit-safe
      mode for good (held references stay current). Engine-internal edits set `projectionEdited`. Unedited
      projections are never sent back, so a stale mirror can't roll Rust back.
- [x] New read-only API `readChunk`/`readChunks`; the view, `ChunkHex`, `GoalsSystem` and
      `SimulationChunkView` use it, so the game never enters edit-safe mode.
- [x] Goals/scenario/tutorial evaluation moved from `engine.onTick` to `evaluateProgress()` in the view's
      displayed tick; per tick it read statistics and pulled a full snapshot.
- [x] ~~Batch ticks~~: not needed. A light step costs ~0.2–1.5 ms, so `advance(n)` stays a loop and year-end
      handling stays per tick.

**Results**
| Measure | Before | After |
|---|---|---|
| Bare tick, 3×3 saturated | ~33 ms | ~0.5 ms |
| Season (90 ticks), 6×6 saturated, bare engine | ~12 s (est.) | ~135 ms |
| Season in the app (research observation every 10 ticks) | — | ~780 ms ✓ (target < 1 s) |
| Full test suite | 286 s, 13 timeouts | 22 s, 0 timeouts |
| Tick that reads the world, 6×6 saturated | ~130 ms | 45–55 ms ✗ (target 16 ms) |

A read still costs Rust serializing a 7.4 MB snapshot (~17 ms) plus JSON parsing (~27 ms), and in the browser
the view holds the engine in a deep Vue `ref`, so every engine/chunk access goes through reactive proxies (a
refresh is ~66 ms there). Follow-ups:
- [x] (C0.) Compact genetics (7 trait objects repeating static fields plus mutation history, per plant and seed) when
      A6 reworks genetics for two-parent crossing; that is most of the 7.4 MB.
- [x] Hold the engine in `shallowRef` and re-render the map from an explicit world-version signal. Done: D0
      made the engine raw and added `viewVersion`; now `WorldChunk` is raw too (the selected hex and follow
      targets sat in plain refs and were deep-proxied) and both engine refs are `shallowRef`. Test:
      `simulationengine.spec` checks that neither the engine nor a hex is proxied when held in a ref.
- [x] Research observation every 10 ticks pulls a snapshot; move it into the KnowledgeStore work (A4). Done:
      the store reads plants with `readChunks` once per displayed tick.

### A1. Time as the main control
Trial (2026-09-23): with the 12 catalogue plants loaded as-is on a 6×6 world for two years, Red Fescue takes
over (2,055 plants, hitting the chunk cap), moss and clover reproduce weakly, and no shrub or tree ever sets
seed; Bluebell and Scots Pine die out in year one. The adapter maps real values literally (e.g. oak flowers at
30% of max biomass 15 with growth 0.08), which takes decades of game days. A player sees 5–10 game years.

- [x] **A1.0 Catalogue species in the game.** `SpeciesRegistry` loads the 12 catalogue plants (170 lines of invented
      species removed); scenarios and `research-schema.sql` use real ids (Healing Fern → Lady Fern, Shadow Moss →
      Cushion Moss, Crimson Oak → English Oak; Drought Survival starts with grass, Hawthorn and Scots Pine).
      Balance layer in the adapter: maturity from the real `reproduction_age`, woody plants on a 5× clock
      (lifespan, maturity and growth), 60 seeds by default, 20 days of seed dormancy; Red Fescue tuned to 40 seeds
      (it spreads mostly by tillers). Rust scales seed output by `seedProduction` (120 = old rate) and damps
      germination by crowding from the same species. `applyScenarioConditions({ establishedSpecies })` starts
      adult plants. Fixed along the way: biomes came from a cold-hardiness heuristic (oak and beech were
      "boreal"); they now come from `biome_associations`, whose loader was overwriting temperate forest with
      forest-edge species.
      `catalogue_balance.spec.ts`: after 2 years Red Fescue ~40%, White Clover ~30%, Hawthorn ~16%, Bluebell ~14%,
      all setting seed; same shares across four seeds.
- [x] **A1.1 Phenology from the catalogue (Rust).** `ecology.floweringSeasons/fruitingSeasons/dormantSeasons` drive
      the stage; seeds only while fruiting; `maturityDays`; spring germination ×2; `flowering_started` and
      `seeds_ripe` events. New `dormant_season` column: Bluebell is a spring ephemeral (dormant summer–autumn,
      seed ripe end of spring). Dormant plants don't grow and take a quarter of environmental stress (winter too).
      Rust tests: `catalogue_phenology_flowers_and_seeds_only_in_listed_seasons`,
      `summer_dormancy_lets_spring_ephemerals_ride_out_drought`.
- [x] **A1.2 Time bar.** Play/Pause, Week (7 days), Season (to the first day of the next season). Week/Season run as
      a time-lapse (2 or 6 ticks per animation frame), stop at year end, then pause. `updateOnce` split into
      `engine.update()` + `refreshView()`.
- [x] **A1.3 Digest.** `src/game/digest.ts` `buildDigest()` (5 unit tests): season change, species lost, flowering and
      seed by hex count, notable spread/decline with the main cause, weather. Kit dialog after Week/Season with
      Inspect links that select the hex.

Follow-ups found in A1:
- [x] (Done with the starting meadow, then B2 sites.) A new game still opens on Red Fescue alone; the slice's starting meadow (established Fescue, Clover, Bluebell,
      Hawthorn) should be the default start. Belongs with the slice scenario.
- [x] (Removed in A6.) Legacy predetermined hybrids (Purifier Moss etc.) still name invented parents; the Modify intervention uses
      them. Remove with A6.
- [x] (C0.) The Recent Events list misses births during a time-lapse (it diffs species per refresh, not per tick);
      rebuild it from journal events with the knowledge store (A4).

### A2. Fauna that emerges
Today `pollinatorDensity` is a formula (diversity, canopy, light, pollution) and birds are three fake kinds
(swift/robin/owl from canopy and vitality). Replace both with animals that respond to what grows.

- [x] **A2.1 Fauna definitions.** `src/simulation/faunaDefinitions.ts` builds them from the catalogue; sent with the
      plant definitions. Birds forage 1 hex (2 if over 150 g); capacity per forage unit 0.6 for pollinators, 0.35
      for birds; bird pollution tolerance defaults to 0.5 (not in the bird table).
- [x] **A2.2 Populations (Rust).** `components.fauna` plus `fauna_system`: capacity from own forage + half the
      average within range, logistic growth, immigration, colonisation from beyond the map, unseen overwintering,
      larval-host requirement. Events `fauna_arrived`, `fauna_left`, `first_sighting`. Projection adds `fauna` and
      derives `pollinatorDensity`/`birds`/`birdsActivity` from real animals (fake swift/robin/owl removed).
- [x] **A2.3 Interactions.** Each bloom records how well it was pollinated while flowering (`pollinated`), which
      sets seed set when it fruits, so spring bee visits fill autumn Hawthorn berries. Fruit-eating birds raise the
      chance seed leaves the patch. `interaction_observed` once per hex, pair and season.
- [x] **A2.4 Vegetative spread.** `clonal_method` column (Red Fescue and Bracken rhizomes, White Clover stolons,
      Bluebell bulbs); `clonal_system` adds unchanged clones beside established plants, crowded like seedlings.
- [x] **A2.5 Tests.** Rust: bees only come to flowers they feed on (and replay exactly), butterflies settle only
      with their larval host, spring visits raise the autumn seed crop, runners spread a seedless plant.
      TS: `fauna_definitions.spec.ts`; the balance test also requires Bumblebee, Common Blue and Blackbird within two
      years (plants after two years: ~37% grass, 33% clover, 16% hawthorn, 15% bluebell). Dispersal test now uses
      a clover patch across three seeds (grass alone seeds too rarely once rhizomes fill a chunk).
- [x] **A2.6 Digest.** First sightings, pairs seen together, arrivals; at most 8 lines with "…and N more".

Follow-ups found in A2:
- [x] (A4: the digest reports only pairs new to the player.) Every "seen together" pair repeats each season; show only pairs new to the player once the knowledge store
      exists (A4).
- [x] Pollinators reach all 36 hexes within a season of the centre flowering; revisit spread rates when the map
      has distinct habitats. No longer true (2026-10-01): animals now live where they feed. Measured over two
      untouched years: meadow 9–15 of 36 hexes (the flowering 9 plus neighbours), wetland 8–10, chalk 2–11,
      woodland 0. No rate change.
- [x] Untouched woodland gets no pollinators in two years, although 9 hexes flower each spring. Correct, no change:
      everything it starts with is wind-pollinated (oak, birch, hazel; bracken is a fern), so a clear-fell offers
      no nectar. Pollinators come with the insect-pollinated starter seed (primrose, wood anemone, bramble): the
      scripted playthrough has 0 kinds through year 4, 2 in year 5 (the site's target) and 3 in year 6.
- [x] (A3; B3 wetland needs standing water.) Hex textures switch to wetland above 0.75 moisture, so most of the map turns to water every spring (A3).
- [x] (Done.) Default game start: make the slice meadow the new-game world (today a new game has grass only, so only
      finches come).

### A3. Consequence first, numbers last
- [x] **Hex description.** `src/game/hexDescription.ts` `describeHex()` (5 unit tests) replaces three copies of a
      moisture-based classifier. Habitat comes from what grows: blighted (pollution), bare, woodland/scrub (≥3 woody
      plants and ≥25% of the patch), dry grassland, meadow. It drives the tile (scrub uses the grassland tile with
      scattered trees), the info card title ("Bluebell meadow", "Common Hawthorn scrub") and a phrase
      ("Red Fescue and White Clover in flower. Seen here: Buff-tailed Bumblebee"). No wetland until the engine has
      standing water or the catalogue wetland plants; wet spring soil no longer turns the map to water.
      `src/game/speciesInfo.ts` gives names and kinds for plants and animals (the digest uses it too).
- [x] **Animals on the map.** Up to 6 sprites per hex, placed stably from a hash: bees and hoverflies loop,
      butterflies drift and flap (inline SVG; the kit has no butterfly), birds hop; still under reduced motion.
      Rust: a hex with no food of its own gets only a tenth of nearby food, so animals live where they feed instead
      of over bare ground.
- [x] **Measurements lens.** Replaces the Overlays panel, off by default. Off: the info card lists plants (with
      what they are doing) and animals; World Overview shows plant species, plants, bird and pollinator species,
      and bars without values. On: vitality/moisture/pollution/temperature readings, bar values and the six map
      overlays; switching off clears the overlay.

Follow-ups found in A3:
- [x] Sprites are small at the 6×6 map scale; birds are rarely visible. Cause: a hex draws at most 6 sprites,
      most numerous first, so two bee species filled them all. Every animal is now drawn once before any is
      drawn twice (`chunk_hex.spec`). Birds were already drawn larger (15% against 12%).
- [x] A kit-style butterfly (and hoverfly) illustration would replace the SVG stand-in and the reused bee icon.
      Done: stained-glass butterfly, hoverfly and moth sprites in `hexTiles.ts`; the inline stand-in is gone.

### A4. Knowledge store and Codex
The research system counts per-organism "observations" every 10 ticks and unlocks traits at thresholds; the
player never sees an observation happen. The knowledge store replaces it with what the player witnesses.

- [x] **A4.1 Knowledge model.** `src/game/knowledge.ts`: plain JSON (saved with the game). `see(plantIds)` for plants
      on the map; `learn(events)` for `first_sighting`, `flowering_started`/`seeds_ripe` (the seasons a plant was
      seen flowering/fruiting), clonal `species_spawn` (spreads without seed), `interaction_observed`. Returns
      discoveries for toasts. Codex entries compare knowledge with catalogue truth: each fact slot is known or `?`.
- [x] **A4.2 Store.** Pinia `knowledgeStore`, fed from new journal events on each displayed tick; saved/loaded with
      snapshots. The digest keeps only pairs new to the player.
- [x] **A4.3 Codex.** Replaces the field guide and the Species dock tab: Plants / Pollinators / Birds /
      Interactions with known/total, entries with `?` slots and partners, and a graph of known links (plain SVG).
      Toast on each new species or interaction.
- [x] **A4.4 Retire the research system.** Research goals read a knowledge summary (species known, entries
      complete, interactions witnessed; "500 observations" becomes "witness 5 interactions"). Delete
      `ResearchSystem`, `researchStore`, `FieldGuidePanel`, `SpeciesDiscoveryModal`, the engine's periodic
      observation and their tests.

Done (2026-09-23). Full suite: 198 passed, 18 failed, all failures known before A4 (points economy → A5,
year-end copy, diffusion/death-cause singles). In the browser: toasts on discovery, digest lists only new pairs,
Codex tabs with `?` slots and the link graph.
Follow-ups found in A4:
- [x] The graph is two columns of names; with many links it needs grouping or a force layout. Done without a
      force layout (`game/interactionGraph.ts`): animals grouped by kind under headings, each plant set beside
      the animals that feed on it; the list below has one line per animal and what it takes.
- [x] (C0: they open the Codex on the right tab.) Toasts do not link to the Codex entry they announce.

### A5. Collect and plant
Seeds are the only currency. Points, daily income and intervention costs go; cooldowns stay on the
environmental interventions (irrigate, cleanse, ritual, hybridize) so they cannot be spammed.

- [x] **A5.1 Rust inventory.** `World.inventory: Vec<Seed>`, saved with the world. Command `collect` on a hex
      takes one seed from each fruiting plant there whose seed has ripened (reserve ≥ 0.1, about ten days for a
      grass), up to 3 per species; the seed inherits the plant's genetics and the plant's reserve resets, so a
      harvest costs the wild seed rain and repeat visits wait for seed to ripen again. Nothing ripe → error.
      `plant` takes the oldest seed of that species and the plant inherits its genetics; no seed → error.
      `sync` accepts `addSeeds: {speciesId: count}` for the starter packet and rewards. The snapshot projects
      `inventory: {speciesId: count}`. Event `seeds_collected`.
- [x] **A5.2 Economy.** Deleted `GameplayEconomy`, points in `interventionStore`, costs in
      `InterventionManager`, `startingPoints`/`rewardPoints` in scenarios. New games start with 3 Goat Willow
      and 3 Silver Birch. A completed goal sends 3 seeds of the first catalogue plant neither on the map nor in
      the pouch.
- [x] **A5.3 UI.** A hex card with fruiting plants shows "Collect seeds". The pouch lists seeds in hand with
      counts. With Plant armed, clicking a hex shows the habitat fit in words (moisture, ground light,
      pollution, soil, from the engine's stress terms) and "Plant here"; nothing is spent until it is pressed.
      Intervention results appear as toasts (the store's message was previously shown nowhere).
- [x] **A5.4 Tests.** Rust: collect/plant inventory rules. `seed_economy.spec.ts` replaces
      `intervention_store`, `intervention_flow` and `complete_gameplay` (points-based); planting tests add seeds.

Done (2026-09-23). Full suite: 171 passed, 7 failed, all known (year-end copy 5, diffusion, death cause). The
old `simulationengine` failure (planted a non-existent `oak`) is fixed. In the browser: plant with fit words,
goal rewards bring distinct species, collect from ripe fescue.
Follow-ups found in A5:
- [x] Collecting seed a plant gave only on fruiting start is impossible for about ten days; the hex card could
      say "ripening" instead of offering Collect until then. Done: `describeHex` counts ripe plants per species
      (`isRipe`); a row reads "ripening" or "seed ripe", and Collect shows only when something is ripe. This
      also offers Collect when a species is partly still in flower, which it did not before.
- [x] Reward toasts can be pushed out by a burst of discovery toasts after a Season. Done: `useToasts` has
      `reward`; over the limit, the oldest non-reward toast goes first (`toasts.spec`).
- [x] (Removed in A6.) The legacy `hybridize` intervention still creates effect residues; A6 replaces it.

### A6. Hybridization v1
Decided 2026-09-23: only plants of the same genus cross, as in nature, so the catalogue gains real partner
species; hand-pollinated plants set hybrid seed on the plant, collected with A5's Collect.

- [x] **A6.1 Partner species.** SQLite + catalogue: Spanish Bluebell (*Hyacinthoides hispanica*), Midland
      Hawthorn (*Crataegus laevigata*), Downy Birch (*Betula pubescens*), Sessile Oak (*Quercus petraea*), with
      their pollinator, disperser and feeding links. The starting meadow gains an established Spanish Bluebell
      patch, a garden escape as in Britain, so a cross is possible in the first spring.
- [x] **A6.2 Rust crossing.** `SpeciesDefinition.genus` (adapter: first word of the scientific name) and
      `hybridOf` (base parent species). Command `cross {receiver, donor}` on a hex: both species flowering
      there, same genus, different species; else an error naming why. The receiver's first unpollinated
      flowering plant takes `pollen` (donor species + genetics) and full pollination. Every seed that plant
      sets this bloom (dropped or collected) is hybrid: species `hybrid_<base parents sorted>` (a backcross
      stays in the same hybrid taxon), created on first use with each numeric trait the mean of the base
      parents and flowering/fruiting seasons their union; genetics per trait uniform between the two parents
      from the seeded RNG, then the usual mutation. Pollen clears when the next bloom starts. Snapshot projects
      hybrid definitions. Remove the legacy `hybridize` command and habitat `hybrids` effect residues.
- [x] **A6.3 TS.** The engine registers hybrid definitions from the snapshot (parent's fields, Rust's
      blended values). `src/game/hybrids.ts`: deterministic name from the id (descriptor + the parents' last
      name word, "Dusk Bluebell"), pedigree text, genus compatibility for instant UI feedback. The player can
      rename; names live in the knowledge store and are saved. The Codex lists known hybrids under Plants with
      pedigree and a rename field. Delete `HybridizationSystem`, `HybridizationTree`, registry hybrid recipes
      and `WorldChunk` hybrids; the Modify button and its dock tab go.
- [x] **A6.4 UI.** The hex card offers "Cross-pollinate" when two or more species flower there: pick pollen
      donor and receiver among them, with the compatibility reason before committing. Toast on success.
- [x] **A6.5 Tests.** Rust: cross rules, hybrid seed and definition, backcross id, determinism and save/load.
      TS: names, Codex pedigree, rename persistence, registration from snapshot.

Out of scope, kept as follow-ups: genetics compaction (A0.5 follow-up); spontaneous wild hybrids between
co-flowering congeners (Milestone B rare events).

Done (2026-09-24). Full suite: 7 known failures only (year-end copy 5, diffusion, death cause); Rust 21 tests.
In the browser, from a fresh game: cross Bluebell × Spanish Bluebell in spring, collect "Mist Bluebell" seed
about ten weeks later, plant it (fit words apply), Codex entry with formula and pedigree, rename.
Follow-ups found in A6:
- [x] (B0.) Fauna forage links are keyed by plant id, so bees ignore hybrid bluebells and they set little seed.
      Hybrids should inherit their parents' links in `buildFaunaDefinitions`/Rust.
- [x] Hybrid facts in the Codex are the parents' (union of seasons); nothing yet shows that individuals vary.
      Belongs with the trait histograms in Milestone C. Mostly done by C: the engine records a baseline for any
      species, hybrids included, once it has 5 plants, and the notebook compares seedlings. Left: a hybrid's
      first few plants showed no histogram; now any living species without a baseline shows "How they vary"
      (spread now, no "then").

**Milestone A acceptance:** from a fresh save, a player completes the full loop within about 30 minutes without
opening the Inspect lens. It's deterministic: the same seed and the same player commands give an identical
Codex. Rust has unit tests for fauna arrival, interaction events and crossing; TS has reducer tests for the
knowledge store.

---

## Milestone B: breadth and the restoration loop
Decided 2026-09-24: sites are separate maps with one shared Codex and seed pouch (hybrids bred in one site can
restore another); three sites (meadow, woodland, wetland); cause tracking comes first because site stages and
mysteries both explain themselves through it.

- [x] **B0 Carry-over.** Hybrids inherit their parents' fauna links (bees visit hybrid bluebells).
- [x] **B1 Causes and ecosystem shift.** Rust names each plant's limiting factor from the stress terms it
      already computes (drought, waterlogging, cold, heat, shade, pollution, crowding, no pollinator, age) and
      projects the worst per species per hex. Death events carry that factor as their cause. The hex card says
      why a plant struggles ("struggling: too dry"). The collapse pause becomes an "Ecosystem shift" dialog
      listing the causes the player witnessed, with Inspect (the worst-hit hex) and Continue; Restart goes.
      Done (2026-09-24): limit = the stress costing the most health per day while health falls, or `old_age`
      past lifespan; "no pollinator" is derived in the projection for a fruiting bloom nothing visited. Death
      causes now: drought, waterlogging, cold, heat, shade, pollution, crowding, old_age. Wording in
      `src/game/causes.ts`. Browser: meadow hawthorn/clover read "no pollinator visits" in autumn; a polluted
      map ends in "Pollution took 74 plants: Spanish Bluebell and Bluebell." and Continue resumes time.
      Follow-up: the legacy TS update loop in `WorldChunk` (`CauseOfDeath`, `updateSpecies`) is dead code.
- [x] **B2 Restoration sites.** Replaces scenarios (`ScenarioSystem`, `scenarioStore`, `ScenarioSelector`,
      `ScenarioProgress` and their tests go).
  - [x] B2.1 `src/game/sites.ts`: each site has a map (size, seed), starting conditions, established plants,
        targets and the site it unlocks. Stages are shared and untimed: degraded → pioneers (plants cover a
        share of hexes) → pollinators (kinds visiting) → birds (kinds present) → stable (every target held at
        four season changes in a row). Reached stages stay reached. `surveySite(chunks)` measures a map.
        Sites for B2: the meadow (today's start) and a clear-felled woodland (bracken, a few old oaks and
        birches; target includes woodland birds). Wetland arrives with B3.
  - [x] B2.2 Rust sync accepts a whole `inventory` (seeds with genetics) so the pouch can travel, and the
        engine sends every registry species including bred hybrids, which are the player's to take along.
  - [x] B2.3 `profileStore`: current site, per-site progress, unlocked sites and the Codex, kept in
        localStorage across sites. Saves are per site (SimDB rows carry `siteId`). Travelling saves the
        current site, carries the pouch, then loads the target's latest save or founds it fresh.
  - [x] B2.4 UI: the right-hand card becomes the site: name, stage ladder with the next target in words,
        goals below, and "Sites" opens a selector (locked, stage reached, Travel). Reaching stable says so and
        unlocks the next site.
  - [x] B2.5 Tests: stage evaluation (including the four-season hold), survey, pouch travel with a hybrid
        seed, per-site saves.
      Done (2026-09-24). Browser: meadow card with stage ladder and next target; Sites dialog (locked site
      names what opens it); travel founds Felled Wood with woodland tiles, carries the pouch plus its starter
      seeds; travel back resumes the meadow save with the carried pouch; a reload resumes the current site.
      Fixed while testing: arriving now saves the site, so a reload keeps the pouch carried in.
      Follow-ups: goals are still per world and generic; the site card image is the old scenario art; a
      profile reset ("new journey") has no button yet.
- [x] **B3 Wetland hydrology.**
  - [x] B3.1 Rust: `Habitat.elevation` (0 low … 1 high, default flat 0.5) and `Biome.standing_water` (pond
        depth). Water moves between neighbours by head (soil moisture + standing water + elevation × relief),
        limited by what the source holds, so slopes drain into hollows; a flat map behaves as today. Soil past
        saturation becomes standing water, which evaporates faster than soil and dries in a hot summer. Deep
        drainage scales with elevation (a hollow keeps its water).
  - [x] B3.2 Flooding: species gain `floodTolerance` (SQLite column, adapter, Rust); standing water stresses a
        plant by `standing × (1 − floodTolerance)` as waterlogging. Goat Willow, Downy Birch and Lady Fern get
        real values; true wetland flora comes with B4.
  - [x] B3.3 TS: sites choose terrain (flat, basin); the engine writes elevation into the chunks it founds.
        Hex description gains `wetland` (saturated or shallow water with plants: "… marsh") and `open_water`
        ("Pond"), with the water tile; the moisture overlay shows standing water.
  - [x] B3.4 The Wet Hollow site: a drained basin (low moisture at founding) that refills from rain, starting
        with a few willows and birches; unlocked by Felled Wood.
  - [x] B3.5 Tests: Rust (a basin collects water and forms a pond on its floor; a flat map matches today; a
        pond dries in a hot spell; flood-intolerant plants die of waterlogging, tolerant ones do not), TS
        (habitats, terrain, site).
      Done (2026-09-24). Added while testing: surface runoff (standing water drains by elevation, so level
      ground sheds a downpour and only hollows hold it; without it rain drowned the flat meadow), and the
      basin's floor hexes sit at height 0. Browser: Wet Hollow's floor turns to marsh after its first spring;
      grass, birch and willow there read "waterlogged". Also fixed: a projected plant `limit` no longer sticks
      in the plant's record on sync; `engine_diffusion` compares against a same-weather twin.
      Follow-ups: the moisture overlay does not distinguish ponds; wetland flora comes with B4.
- [x] **B4 Catalogue breadth.** All real species with trait values from their ecology. Congeners only where
      they hybridise in the wild (the crossing rule is by genus).
  - [x] Plants 16 → 41 (the list below is 25 new). Meadow: Common Knapweed, Bird's-foot Trefoil, Oxeye Daisy, Yellow Rattle, Meadow
        Buttercup, Common Sorrel, Yarrow, Cowslip. Woodland: Primrose (× Cowslip → false oxlip), Wood Anemone,
        Hazel, Holly, Honeysuckle, Common Dog-violet, Bramble. Wetland: Alder, Marsh Marigold, Yellow Flag,
        Purple Loosestrife, Meadowsweet, Ragged-Robin, Grey Willow (× Goat Willow), Cuckooflower, Alder
        Buckthorn. Edge: Common Nettle.
  - [x] Pollinators 4 → 15: Red-tailed Bumblebee, Common Carder Bee, Tawny Mining Bee, Meadow Brown,
        Orange-tip, Small Copper, Brimstone, Peacock, Silver-washed Fritillary, Six-spot Burnet, Drone Fly;
        each butterfly and moth with its real larval host.
  - [x] Birds 12 → 15: Siskin (alder and birch seed), Reed Bunting, Reed Warbler (a summer migrant).
  - [x] Fauna builder: a bird's diet decides what it takes (a granivore on a tree takes seed, not insects);
        long-distance migrants are present in spring and summer only.
  - [x] Sites use the new flora: wetland starts with Grey Willow, Meadowsweet and Marsh Marigold patches and
        Yellow Flag seed; woodland gets Hazel, Primrose and Wood Anemone.
  - [x] Tests: catalogue integrity (every butterfly has a host in the catalogue, every link names real
        species), balance of the starting meadow, counts in Codex tests.
      Done (2026-09-24): 41 plants, 15 birds, 15 pollinators, 131 interactions. Every site as founded holds
      its plants for two years, sets seed and draws animals (`catalogue_balance.spec` per site; the wetland
      draws Reed Warbler and Reed Bunting, Siskin once Alder is sown). Codex shows 41 / 15 / 15.
      Follow-ups: moth and butterfly sprites share the SVG stand-in; Alder, a N-fixer, does not yet enrich soil
      (no engine effect for nitrogen fixation).
- [x] **B5 Connectivity.**
  - [x] B5.1 Rust: hexes holding plants are habitat. Two habitat hexes are linked for an animal when they lie
        within its foraging range of each other. Animals spread only along links, and new ones arrive from
        beyond the map only into habitat linked to the border (within range of the edge). A patch cut off by
        bare ground waits for a corridor; a bumblebee (range 2) crosses a gap a Common Blue (range 1) cannot.
  - [x] B5.2 Landscape patches (plant-holding hexes, touching neighbours): when a hex newly holding plants
        joins two patches of at least two hexes each, emit `corridor_formed`. Patch labels are saved with the
        world so a load does not re-announce.
  - [x] B5.3 TS: digest line "A corridor now joins two patches of habitat" with Inspect.
  - [x] B5.4 Tests: an isolated patch gets bees but not a range-1 butterfly until a corridor reaches it; the
        corridor event; every site as founded still draws its animals (the balance spec).
      Done (2026-09-24). Effect on the sites as founded: the meadow still draws Common Blue within two years
      (cover spreads to the edge); in Wet Hollow the short-range, spring-only Tawny Mining Bee no longer
      arrives within two years until cover links the hollow to the edge.
      Follow-ups: the map does not yet show which hexes are cut off; a hint on the hex card ("no way in for
      butterflies") would make corridors discoverable.
- [x] **B6 Mysteries.** Each site has one anomaly with a cause the simulation really produces, checked by
      probing the sites before authoring (a pond that dries each summer and fritillaries on bramble were
      dropped: shade does not keep the pond, and fritillaries arrive too rarely to rely on).
  - [x] `src/game/mysteries.ts`: a mystery has a question, a clue, an explanation, and two predicates over
        the site's map and season: noticed (the symptom) and solved (the cause gone). Pure and testable.
        - Old Meadow: "Clover blooms everywhere, so why do no Common Blues come?" Isolation: the butterfly
          flies only a hex, and the meadow is an island until cover reaches the edge.
        - Felled Wood: "Why is the wood silent all summer?" No summer nectar: oak, birch, hazel and bracken
          feed no bees. Solved by two kinds of pollinator in a summer (bramble, honeysuckle).
        - Wet Hollow: "The willows flower in early spring, so why do their catkins set no seed?" Spring bees
          cannot reach the hollow; solved when a later crop is mostly pollinated.
  - [x] Knowledge records each mystery (noticed, solved) with the Codex in the profile; toasts on both.
  - [x] Codex "Mysteries" tab: the question, the clue while open, the explanation once solved.
  - [x] Tests: predicates on made-up maps; notice-then-solve in the knowledge reducer; the meadow's mystery
        appears in the first summer and resolves by the second year in a real run.
      Done (2026-09-24). Browser: the first summer in the Old Meadow brings "A mystery: Clover blooms all over
      the meadow…" and the Codex's Mysteries tab lists it with its clue.
      Follow-ups: all three causes are about pollinators and reach; a water or soil mystery needs a mechanic
      the player can change (e.g. a pond that can be deepened). The clue shows at once rather than after a
      season unsolved.
- [x] **B7 Rare events.** At most one per season, rolled from the world's seeded RNG at the season's start
      among the events whose conditions hold; each has a real effect in the engine.
  - [x] Rust `rare_events.rs`:
        - Superbloom (spring, after a wet winter): buried seed germinates three times as readily all spring.
        - Mast year (autumn, three or more trees fruiting): trees set three times the seed this autumn.
        - Butterfly migration (summer, warm): butterflies arrive where their nectar flowers, regardless of
          reach.
        - Temporary pond (spring or autumn): a downpour leaves standing water in the lowest hex.
        - Spontaneous hybrid (two congeners flowering in one hex with a pollinator present): the insects do
          what the player does by hand.
        - Ancient seed (a bare hex): a species absent from the map whose moisture needs the hex meets
          sprouts there.
        Timed effects are saved with the world. `trigger_rare_event` lets tests (and later tools) force one.
  - [x] TS: `src/game/rareEvents.ts` words each event; the digest shows it and a toast announces it.
  - [x] Tests: each event's effect and condition in Rust; at most one per season and deterministic over
        years; digest wording.
      Done (2026-09-24). A season brings an event with chance 0.25, chosen among those whose conditions hold.
      Browser: the Old Meadow's first summer brought "Honeysuckle sprouted from seed buried long ago." in the
      digest, a toast, and a new Codex entry. The balance cap on one species' share went from 0.5 to 0.6: rare
      events shift the RNG, and the wetland (a drained pasture) came out at 50.1% grass; the check is for
      monocultures.
      Follow-ups: the ancient seed can bring any absent species whose moisture needs the hex meets, including
      trees into a meadow; it could favour the site's own flora.

## Milestone C: depth

Decided 2026-09-24: selection happens through play (the yearly seed-selection pause and its master-genome
machinery go); activities are the ★ items from the activity list given that day, with the rest in the backlog
below. Two rules for every activity: it takes 10–60 s of real time with the simulation paused, and it
reveals knowledge the player then holds (estimates and words), not the engine's raw values.

### C0. Foundations
- [x] **Compact genetics** (the A0.5 follow-up): Rust genetics become `{traits: {id: value}, generation,
      parents}` instead of seven objects repeating static fields plus a mutation log. Keep the five traits the
      engine uses (drought tolerance, cold resistance, growth efficiency, reproductive vigour, nutrient
      efficiency) and drop the two it never reads. Old saves convert on load. Expected: the snapshot shrinks
      several-fold, and ticks that read the world get faster.
- [x] **Retire the year-end selection:** `YearEndSeedSelection`, the engine's master/pending genomes and
      selected seeds, the TS `GeneticSystem`, and their tests (`yearend_workflow`, `engine_year_end_*`,
      `vegetation_master_genome_germination`, `genetic_mutation_coverage`). Seasons no longer stop at day 360.
- [x] **Provenance:** a seed records its mother, father (if crossed) and the site it was collected on.
- [x] **Follow-up sweep:** the Recent Events list rebuilt from journal events (it misses births during a
      time-lapse); toasts link to their Codex entry.
      Done (2026-09-24). Found while measuring: since A0 every plant's traits reached Rust as `{}` (the TS
      genome kept traits in a `Map`, which JSON turns into an empty object), so all plants had ordinary traits
      and nothing heritable varied; only the mutation log grew. Now founders get slightly varied traits from
      the seeded RNG and seeds inherit real values. A plant's record is therefore larger than the old empty one
      (≈640 vs ≈440 bytes in the projection; a snapshot takes ~2 ms either way), so the planned size saving
      does not apply. Rare events can be switched off per world (`rareEvents`) so each mechanic's Rust test
      runs without them. Full suite: 184 passed, 0 failed.

### C1. Individuals: mark & revisit ★
- [x] Rust `tags`: a record per tagged plant, kept after it dies: label (#M17, the site's initial and a
      number), species, why it was tagged (planted / hybrid / chosen), optional name, seeds set, descendants
      that germinated, and its death (day, cause, age). Planting tags the plant; a cross-pollinated seed that
      germinates is tagged as a hybrid; command `tag {instanceId, name?}` tags any plant or names a tagged one.
      Event `tagged_died`.
- [x] **Journal** (dock tab and modal): each tagged plant with its label and name, species, where it grows,
      age, stage and health in words, parents (by label when tagged), seeds set, descendants; the dead below
      with their cause. Rename in place.
- [x] Hex card: "Tag" beside each plant kind tags its oldest untagged plant there.
- [x] Toast on a tagged plant's death ("#M17, your Sessile Oak, died of drought at 12 years"), opening the
      Journal.
- [x] Tests: Rust (planting tags; seeds and descendants counted; death recorded once; a crossed seedling is
      tagged; names), TS (journal wording).
- Done: 41 Rust and 187 TS tests pass. In the browser, a planted Goat Willow shows as "Planted by you"; tagging a
      Red Fescue from the hex card keeps the Plant tool armed; renaming works; statuses update as time passes.

### C2. Seed collecting ★ and choosing seed parents ★
- [x] Collect opens a panel of the ripe plants in the hex, each with its traits in words ("hardy in drought",
      "vigorous"), never the values. Built: a trait shows only when it is at least 0.1 from the ordinary 0.5;
      the rest read "ordinary for its kind". (Not built: words that depend on what the player has watched.)
- [x] The player picks which plants give seed (`collect {instanceIds}`, one seed per plant). A seed's
      viability is 0.35 + 0.6 × how ripe its plant was (0.41 barely ripe … 0.95 fully ripe; packet seed
      0.95); planting rolls it, and a dead seed is spent with "did not come up".
- [x] **Adaptation in the Codex:** each plant card at the current site has "How they have changed here":
      per trait, the spread now against the spread first recorded (a per-species baseline the engine takes at
      the first season start with 5+ plants), with the direction of any shift in words. (Changed from "a
      generation ago": generations run from months to decades, so "since first recorded" is what compares.)
      Probe: held at moisture 0.30, mean drought tolerance rose 0.51 → 0.59 in 8 years (0.25: 0.54 → 0.62),
      control flat at 0.505; kept as a Rust test.
- Done: 42 Rust and 191 TS tests pass. In the browser, the panel listed two ripe clovers ("hardy in drought",
  "slow-growing"); collecting the first gave one seed, which, taken while ripening, did not come up; the
  Codex showed the hawthorn's spread per trait.

### C3. Hybrid notebook ★
- [x] Before crossing, the player predicts each trait of the offspring (lower, between, higher than the
      parents). After the seed germinates and the plant is tagged, the notebook compares prediction and outcome.
      Built: Cross-pollinate opens a panel of the flowering plants in the hex (with their traits in words); the
      player picks the seed plant and the pollen plant (only compatible fathers are offered) and may predict any
      trait. `cross {mother, father, prediction}` keeps a notebook record with both parents' traits; the first
      5 seedlings of that pair are noted with theirs. The Journal's "Hybrid notebook" tab shows per trait the
      prediction, how the seedlings fell ("2 between, 1 higher") and whether most matched.
- [x] Also: plants of one species now cross (choosing seed parents within a species); their seedlings are
      tagged "From your cross". Insects' congener crosses (B7) are unchanged.
- Note: seedlings blend their parents with an occasional mutation, so "between" is usually right; the notebook
  teaches that, and mutation is what breaks out of the parents' range.
- Done: 43 Rust and 194 TS tests pass. In the browser, a Bluebell × Spanish Bluebell cross with two
  predictions appears in the notebook, waiting for its seed.

### C4. Measuring the land
- [x] **Soil & water samples ★:** the Measurements toggle and its overlays are gone (the Climate and Hydrology
      tabs keep theirs; the overview shows bars only). "Take a soil & water sample" on the hex card reads pH (with
      its class), moisture, nutrients, pollution and standing water, shown as that reading with its day, and
      "changed since sampling" once any moved by more than 0.15 (pH 0.3). Rust: `Biome.ph`, set per hex from the
      site (meadow 6.5, woodland 5.6, wetland 6.8, ±0.3 by hex); species' catalogue `pHRange` now stresses
      plants off it (0.3 per pH unit, limit `soil_ph`, "the wrong soil"). Existing worlds default to 6.5, inside
      every catalogue range.
- [x] **Water tracing ★:** "Trace the water" follows the strongest outflow hex by hex until the water stops,
      drawn on the map with a moving marker and told in words. Rust projects each hex's `outflow` (per day, to
      each neighbour) from the diffusion step.
- [x] **Seed germination tray ★:** each sample starts a tray of the hex's soil; every buried seed comes up in it
      as often as it is viable. After 14 days the card lists the species (no counts) and a toast says so.
- Done: 46 Rust and 198 TS tests pass. In the browser: a sample of (3, 3) read pH 6.8, neutral; its tray came
  up after two weeks with a toast; a trace from (1, 2) ran to (1, 1) on the map.

### C5. Watching
Decision (2026-09-30): watching reveals. Interactions are no longer learned passively ("Seen together" goes);
birds are no longer sighted on arrival (pollinators still are, on flowers). Unknown animals show as "an
unfamiliar bird / insect", heard ones as "(heard)"; digests name only animals the player knows.
- [x] **Follow a pollinator ★:** "Follow" beside a seen pollinator in the hex card pauses time; the insect
      flies (animated on the map) to a neighbouring hex where its food is on offer, then vanishes from view;
      clicking that hex within 6 s keeps up. Each landing kept up with records the feeding seen there as an
      interaction; keeping up for 4 hops also records its habitat ("Found in: dry grassland") in the Codex.
      Losing it ends the follow.
- [x] **Field photography ★:** "Photo" beside an animal or plant frames it against the hex's tile. An animal
      with its food on offer in the hex is usually caught feeding ("nectaring on White Clover"): that records the
      interaction; any photo of an animal is a sighting (the way birds are now seen). Photos go to a Journal
      "Photos" tab (newest 24 kept).
- [x] **Sound listening ★:** "Listen" on the hex card hears the birds and insects in the hex and its
      neighbours; unseen ones enter the Codex as "Heard, not yet seen" until a sighting.
- [x] **Phenology journal ★:** "Note in calendar" records, for this site and year, the first flower, first
      fruit and first arrival the player notices in the hex (the day they noted it); a Journal "Calendar" tab
      lists them per species and year.
- [x] Tests: knowledge (no passive interactions or bird sightings; heard; photo; notes), follow hops, digest.
- Done: 204 TS tests pass (Rust unchanged, 46). In the browser: listening near (3, 3) heard nothing (no animals
  yet in week 2); "Note in calendar" noted five first flowers; a photo of the Buff-tailed Bumblebee ("resting
  on a leaf") landed in the Photos tab; following it kept up for 4 hops, recorded three interactions and "Found
  in: meadow" in the Codex. Heard-not-seen is covered by tests only (no birds had arrived).

### C6. Common garden experiment ★
- [x] Plant seed of one species from different sites (provenance, C0) side by side in one hex; the Journal
      compares the tagged plants over seasons, separating inherited differences from where they grew.
      Built: the pouch lists a species once per origin when it holds seed from more than one ("White Clover,
      from Wet Hollow × 2", "White Clover, packet seed × 1"), and `plant {origin}` sows that seed. Tags keep
      their hex and seed origin. The Journal's "Common garden" tab groups planted and bred plants of one species
      in one hex by origin: alive/planted, health, size, in flower, seeds set, deaths by cause, with a note that
      differences are inherited (and a warning below three plants per origin). Plant entries say "seed from …".
- Done: 47 Rust and 206 TS tests pass. In the browser: the pouch split White Clover by origin; seed collected
  early on the meadow did not come up; packet and Wet Hollow clover sown in (5, 5) formed a common garden.

### C7. Fungi and fungal inspection ★
- [x] New kingdom: real mycorrhizal and saprotrophic fungi (Fly Agaric with birch, Penny Bun with oak and
      beech, Chanterelle, Honey Fungus, Candlesnuff), their host links, and an engine effect (mycorrhizal
      partners improve nutrient uptake and drought tolerance; fruiting bodies in autumn).
      Built: `fungal_species` table and 31 host links (mycorrhiza / parasitism / decomposition) in the SQLite
      seed; catalogue `fungi`. Rust `fungi.rs`: mycelium per hex grows towards what its hosts support (4 hosts
      = full), starts from spores (0.4%/day) or beside an established patch (3%/day). A full mycorrhizal
      partner removes 30% of its host's drought stress and adds 25% to nutrient uptake; Honey Fungus takes
      0.004 health/day from stressed hosts (limit `root_rot`); dead trees and shrubs leave dead wood, which rots
      into soil three times faster with Candlesnuff in it. Fruiting: mycelium ≥ 0.3 in the fungus's seasons.
      Probe: birches in a dry year kept health 0.58 with Fly Agaric vs 0.22 without.
- [x] Inspecting fruiting bodies in autumn discovers the fungus and its plant partners. Built: the hex card
      lists fruiting bodies ("unfamiliar mushrooms" until inspected); "Inspect the fungi" records each fungus,
      its fruiting season, and its hosts growing in that hex as interactions. Codex gains a Fungi section;
      fungal links join the Interactions total (143).
- Done: 50 Rust and 208 TS tests pass. In the browser (Felled Wood, first autumn): nine hexes fruited;
  inspecting one named Chanterelle, Fly Agaric and Penny Bun with their oak and birch partners.

### C8. Workflow copy
- [x] The guided workflow becomes Explore → Discover → Plant → Observe → Hybridize → Restore: each step ticks
      itself off from what the player has done (a sample or a listen; an interaction in the Codex; a planting; a
      tag or a calendar note; a cross; the site restored), and the first step not yet done is highlighted.
- [x] Dock tabs become Overview · Codex · Seeds · Journal · Sites · Settings. Goals and Events stay as cards on
      the page; Interactions is a Codex tab; the climate and moisture overlays go (samples replaced them).
      Seeds: the pouch by species and origin, each with "Sow" (arms Plant with it). Settings: save, load,
      autosave, play speed, calm view (the old tab only toggled labels the map does not show).
- Done: 208 TS tests, 50 Rust tests pass. In the browser: the six steps showed with only the current one
  described; sowing Goat Willow from Seeds ticked Plant; Settings saved, and changed speed 0.1 s ↔ 0.05 s.
  Milestone C is complete.

**Order:** C0 first. C1 → C2 → C3 → C6 build on individuals and provenance. C4 and C5 depend only on C0 and
can run alongside. C7 is the largest and last. Each step is probed in the simulation before its content is
written, as the mysteries were.

### Backlog: further activities
Quadrat survey, bird watching, track identification, flower observation, seed dispersal watching, rain
observation, canopy light survey, pollinator count, propagation, transplanting, pruning, deadwood placement,
pond shaping (would give Wet Hollow a water mystery the player can solve), stone arrangement, nest box, insect
hotel, compost observation, root inspection, pollen microscopy, seed sorting, reciprocal transplant, map
sketching, night survey (needs nocturnal species), seasonal comparison. Name a hybrid exists since A6.

---

## Milestone D: a polished, whole game

Decided 2026-09-30: four goals, in this order: engine and code health first (the per-tick projection shapes
all UI work), then the graphic interface polished as far as it will go, pacing and the first hour, and more
species with a fourth site. Every step is checked at three sizes (1440×900 laptop, 768 tablet, 375 phone).

Audit (2026-09-30): each tick the view parses the whole world (1.9 MB with 2,300 plants in a 21-year
woodland; 13 ms of a 38 ms tick). At 1440×900 the left column cuts off Interventions; on a phone the map sits
below the workflow and the dock scrolls sideways. The Sites dock icon renders as a blank shape. The map shows
nothing the player made (samples, tags, crosses, traces) or found (fungi, dead wood). Nine modals repeat the
same frame, header and close code. The tutorial describes panels from before Milestone B. 17 type errors
remain in old tests (two in `fieldwork.spec.ts`, from C4).

### D0. Engine and code health
- [x] **Per-tick summary instead of the whole world.** The per-tick read is a summary: plants without place,
      pollen or genetics; seeds with kind and viability only. `readChunksDetailed()` returns every plant in
      full, for the Journal, the Codex adaptation charts and the Collect/Cross panels. A sync keeps what a summary
      leaves out (plant place, pollen, genetics, pollination; seed place, ripening, genetics), so a round trip
      changes nothing (Rust test). The engine is now raw (`markRaw`): Vue proxies had doubled every tick; the
      view follows a `viewVersion` counter bumped on each refresh. Runtime responses parse natively.
      Probe (browser, same world): year 1, 392 plants: summary 106 KB vs 244 KB detailed; update+refresh
      3.3 ms raw vs 6.0 ms proxied. Year 18, 2,294 plants: summary 769 KB vs 1,899 KB; update+refresh 13.6 ms
      (step 9.5) vs 18 ms proxied, where the refresh alone was ~14 ms before D0. Per-hex aggregates would cut
      the summary further but change every reader of plants; not worth it now.
      Also fixed: sync read `ageDays` after the plant record had been taken, so it recomputed age from ticks and
      left `ageDays` in the record.
- [x] Removed the `/simulation-chunk` route and view, `ChunkAnalyzer` (its trends and advice in the inspector
      had no history to draw on), the dead TS update loop in `WorldChunk` (518 → 211 lines) and its test.
- [x] Zero type errors under the root tsconfig: fixed the old tests; deleted `game_balance_analysis` (it tested
      the resource-point economy removed in Milestone A; D2 brings a new harness).
- [x] Saves carry `SAVE_VERSION` (bumped when an old save can no longer be read with defaults). A save the
      engine cannot open no longer blocks the game: the site starts afresh with a plain message, and is saved
      at once so the message comes only once.
- Done: 51 Rust and 206 TS tests pass (worldchunk's two went with the dead code). Browser: map, hex card, counts
  and events follow each tick with the raw engine; the Cross panel shows traits from the detailed read; a save
  marked version 99 opened the meadow afresh with the message, once.
- Noticed for D2: on a fresh meadow three goals complete within the first week ("Field Researcher" among them).

### D1. Graphic interface
- [x] **Layout at every size.** Laptop (1440×900): the workflow's other steps are one compact line each, so
      Time and Interventions fit. Tablet (768): the map beside one column holding both side panels. Phone
      (375): the map first, then Time and Interventions (the workflow last); the hex card is an opaque sheet
      above the dock; the dock's six tabs share the width; the masthead shrinks and its buttons go (the dock
      has Codex and Sites). No sideways scroll at any size.
- [x] **One modal.** `Modal.vue` (frame, title, subtitle, Close, Esc, focus trap, focus returned to what opened
      it, fade-and-rise that respects reduced motion) replaces ten copies: the six panels, Sites, the ecosystem
      shift (must be answered: no Esc), the digest and the photo. The welcome keeps its own until D3.
- [x] **Hex card.** `HexCard.vue`: title, phrase and coordinates; tabs Plants · Animals · Ground (the Ground
      tab holds the sample, tray, trace and fruiting fungi, with a dot once sampled); one ⋯ menu per row (Tag,
      Photograph, Follow); an icon bar with only what applies now (Plant leads when a seed is in hand; Collect,
      Cross and Fungi when the hex has fruit, flowers or fruiting bodies; Sample, Listen, Trace, Note always).
      The same card serves the calm view, which replaces the old slate-styled inspector (deleted).
- [x] **The map shows the player's world.** Parchment badges on a tile for a sample, tagged plants, a cross
      waiting for seedlings (Rust now records a cross's hex), fruiting fungi and dead wood; a moving glint on
      standing water; a dashed rim on the selected hex's neighbours; a tint per season. Badges at least 13 px.
- [x] **Icons.** 18 line icons (`lineIcons.ts`, `LineIcon.vue`) on a 24-unit grid with the kit's stroke; usable
      as inline SVG or as a glyph mask. Seeds and Sites in the dock use them (the blank Sites glyph is gone).
- [x] **Consistency pass.** One focus ring on every control (brass, on parchment and dark frames); brass links on
      dark panels (the blue link had poor contrast there); reduced motion honoured app-wide. Contrast: muted
      text on parchment 6.5:1, card text at 70% on dark green 7.2:1, the limit orange 8.5:1.
- [x] **World at a glance.** Each World Overview figure has a trend line over the last 24 weeks; Recent Events
      groups the same event in several hexes on one day ("Red Fescue sprouted in 3 hexes").
- Done: 51 Rust and 208 TS tests pass. Checked at 375, 768 and 1440 wide: phone map-first with the sheet and
  dock; tablet two columns; laptop left column complete. The row menu tagged a plant; Sample and tag badges
  showed on the tile; Esc closed the Codex and returned focus to its tab; the digest dialog centred.

### D2. Pacing
- [x] **Playthrough harness.** `src/tests/playthrough.balance.ts` (run with `npm run test:balance`, ~90 s): a
      scripted, patient player plays each site for 10 years: sows each kind in its pouch where it fits best,
      listens and photographs where animals are, samples a new hex, tags, notes firsts, inspects fruiting fungi,
      collects fully ripe seed in autumn, crosses once each spring. It prints the day each stage is reached, a
      yearly timeline (cover, kinds, Codex per section, fungal hexes, pouch), rewards received and deaths by
      cause. It replaces `balance_analysis.balance.ts`, which measured the pre-A game.
- [x] Tuned, one change at a time (baseline → after):
  1. **Stable was impossible** (no site in 10 years): stability was judged at each season change, but
     pollinators are not active in winter, so every winter reset the count. Animals seen in the last three
     seasons now count as living here (`SiteProgress.recent`), so a winter passes but a year without them does
     not. The stages read the same yearly figure.
  2. **Goals ran out in the first week and rewarded nothing after.** Three of the four starter goals were met by
     the map itself (2 species known, 2 species growing, pollution low) and nothing replaced them. Goals are now
     six chains following the workflow (Explore: sample 1, 5 hexes; Discover: 3, 10, 25 interactions; Plant: 3
     plantings, 12, 18 kinds; Observe: follow 3 plants, note 5 firsts, complete 3 Codex entries; Hybridize: a
     cross, a crossed seedling; Restore: 3 pollinator kinds, 3 bird kinds, 70% vitality). Four are active; a
     completed goal gives way to the next in its chain, then to a chain not yet begun. Saves from before start
     the chains afresh.
  3. **Rewards did not suit the site** (alder and lady fern sent to a dry meadow piled up unsown). A reward is now
     a missing plant that would like some hex here, and, when the next stage is Pollinators or Birds, one that
     offers flowers to insects or food to birds. Reaching a stage also sends seed.
  4. **Fungi spread too fast** (woodland: 14 hexes in year 1, the whole map by year 3). Spores 0.4% → 0.01% per
     fungus per day, spread from a neighbour 3% → 0.3%, growth 2% → 1% a day. Woodland now: 1, 8, 18, 27, 33
     fungal hexes in years 1–5.

  | Site | Stable (day) before → after | Plant kinds y1 → y9 before → after | Fungi: Codex f5/5 by |
  |---|---|---|---|
  | Meadow | never → 721 (2 yr) | 11 → 11 · 14 → 23 | year 9 |
  | Woodland | never → 1,176 (3.3 yr) | 13 → 12 · 17 → 25 | year 9 (4/5 by year 4) |
  | Wetland | never → 1,085 (3 yr) | 14 → 14 · 17 → 27 | year 8 |

- Done: 51 Rust and 208 TS tests pass (new: winter does not reset stability; goal chains and successors; old goal
  ids; rewards favouring the next stage). Browser: taking a sample completed "First Sample", sent 3 Yarrow
  seeds and brought "Soil Surveyor" (1/5) in its place.
- Left as is, with reasons: the woodland waits on pollinators until sown herbs flower (its trees are
  wind-pollinated), so it is the slowest site, which suits it being second. Early goals still come fast when a
  player explores eagerly (7 rewards in the first six weeks for the scripted player); D3 groups the toasts.

### D3. The first hour
- [x] Welcome rewritten around the six workflow steps; three short cards, no jargon.
- [x] The tutorial becomes hints triggered by state, not by tick: first hex opened, first ripe plant, first
      pollinator on a flower, first autumn fruiting; each shown once, dismissable, pointing at the real control.
- [x] Toasts grouped when several arrive at once ("3 new in your Codex: …").
- [x] Empty states that say what to do next everywhere a list can be empty. Audited 2026-10-01: every list
      already had one (the calendar through its intro line). Collect and Cross now also say what to do next.
- [x] (Added on request) Map tiles and map sprites redrawn as Art Nouveau stained glass.

Done. `tutorialStore` is now a hints store: seven hints (`HINTS`), each waiting for a signal from play (`consider`)
and shown once; "No more hints" turns them off for good. `HintCard` replaces `TooltipOverlay`. On request, hints
sit centred on screen at every size rather than beside a control, so the targeting code went. The welcome is a
`Modal` with three cards and a choice: "Begin, with hints" or "Just play, no hints". `announce.ts` groups a
week's discoveries into one line per kind; goal rewards arrive as one toast per batch. `hexTiles.ts` draws the
eight habitat tiles as SVG (flat colour, whiplash grasses, spiral-crowned trees, lead outline, gilt rim with
curled corners), with a frameless scene for photographs, and the bee and bird sprites. The marsh gets its own
tile in place of the wash over grassland. The painted `hex-*.webp` tiles and their crop lines in
`extract-ui-kit.sh` are gone. Checked in the browser at laptop and phone sizes. 186 TS tests pass; vue-tsc is
clean under both configs. No Rust changes.

### D3b. Cut-outs and type (added on request)
- [x] Kit cut-outs that were placeholders removed: the cropped logo, the portrait strip, the "Hex world" compass
      and "Every habitat matters" pill over the map, the masthead quote, the two dock slogans and the stock
      painting on the site card (now the site's own habitat scene). Their crop lines left `extract-ui-kit.sh`.
- [x] Type: Federant (Secession display) for the wordmark and headings, Alegreya for reading, both self-hosted
      through fontsource so the game needs no network.
- [x] The map takes the freed width and height: the masthead is slimmer, and the portrait column is gone.

### D4. More species and a fourth site
- [x] Catalogue to 61 plants, 20 birds, 20 pollinators (two night-flying hawk-moths among them) and 8 fungi,
      each with real traits, pH ranges and links; balance tests extended to the new site.
- [x] A fourth site: Chalk Pit (pH 7.8, poor soil, a draining slope), unlocked by the Wet Hollow, with the
      `chalk_lime` mystery (plants failing on the wrong soil).
- [x] Re-run the D2 harness on all four sites.
- [x] Chalk still grows wet: fixed in E2 by soil permeability per site.

Done. Found by the harness and fixed: `habitatFit` ignored soil pH (the preview said Wood Anemone likes chalk),
and poor soil ruled out every plant, so rewards fell back to catalogue order. Poor soil is now a caveat, pH a
misfit, and rewards go to the plant suited to the most hexes. Also fixed: the Cross panel follows the hex while
time runs, drops picks that stop flowering, and stays open with the reason when the engine refuses; SimDB gives
way to other tabs and gives up after 5 s instead of hanging the start.

Stable reached (days): meadow 721, woodland 1442, wetland 1085, chalk 812. Woodland varies most with which
rewards arrive (1085 to 1442 across runs this step).

### D sizing and order

| Step | Layer | Size | Depends on |
|---|---|---|---|
| D0 engine and code health | Rust + TS | M | – |
| D1 graphic interface | Vue + CSS | XL | D0 |
| D2 pacing | TS harness + tuning | M | D0 |
| D3 first hour | Vue + copy | S | D1 |
| D4 species and site | data + Rust + Vue | L | D2 |

D2 can run alongside D1 once D0 is in.

---

## Milestone E: learning by goals, water as a puzzle

The player learns the game by following one goal at a time. Water becomes something to read, shape and use: the
beaver, a keystone species released at the start, reshapes how water flows, and restoring a site becomes a puzzle
built on the water it leaves.

### E1. Goals that teach
- [x] One current goal, pinned on the map (not buried in the side card): what to do, which control does it
      (with a pointer to it), and why it matters. The other goals fold into "Later" in the Goals card.
- [x] Goal chains rewritten as a lesson plan, each goal teaching one mechanic, in this order:
      open a hex → listen → sample the soil → sow a plant that suits the site (read the preview) → tag it →
      see a pollinator visit → collect ripe seed → sow your own seed → trace the water → cross two plants →
      raise a crossed seedling → reach each stage. Later goals deepen each mechanic (5 samples, 10 interactions…).
- [x] Finishing a goal shows a short "What you learned" card: the ecology behind it, one or two sentences.
- [x] D3's hints fold into the goals: a goal's pointer does what a hint did, so `HINTS` and `HintCard` go.
      The welcome's "no hints" choice becomes "no pointers".
- [x] Goals per site where the lesson differs: the chalk pit's first goal is to sample the soil and read its pH.
- [x] Old saves: goal ids that no longer exist map to the new chain's first unfinished goal (as in D2).
- [x] Tests: each goal's check; the order is followable by the harness player; the harness's day-to-Stable
      does not get worse.

Done. `GoalsSystem.ts` holds the plan: nine lessons (listen, sample, sow, witness a visit, collect, sow your own
seed, trace, cross, raise a crossed seedling), each with what to do, the controls to point at and what it
teaches, then twelve deeper goals; `goalsFor('chalk')` begins with the sample. "Tag it" became the deeper goal
"Following Lives" (every plant that comes up is tagged anyway); stages stay in the Restoration card. The store
keeps done goals, the chosen focus and the actions the engine does not record (listen, trace, collect), and
checks goals right after an action as well as each tick. `GoalPin` shows the goal on the map (bottom-left, at the
top on a phone, taps pass through) and each lesson's "What you learned" once per player; `usePointer` rings
the control. Hints and `HintCard` are gone; Settings can turn the pointer back on.

Found on the way: a crossed seed that was collected and sown came up tagged "planted", so it never joined its
cross's notebook and "New Blood" could only be met by seed that fell. Sown seed now goes through the same
seedling bookkeeping (Rust, with a test). The harness player now crosses within a species when no congener
flowers, as a player may.

Harness (days to Stable): meadow 721, woodland 1176, wetland 1085, chalk 721, each at least as fast as D4;
every goal done on every site, the first cross on day 28 and the first crossed seedling by day 140 to 168.
Then, on request: the Guided Workflow panel gave way to `GoalsPanel` (current goal open, four later goals to pick
from), so the left column holds the one list to follow; the Restoration card keeps the stages only.

### E2. Water: beaver, watercourses, strandlines
- [x] Soil permeability per site (chalk drains, the hollow's clay holds) in the engine's drainage. Fixes the
      wet chalk left open in D4. Rust.
      Done: `Biome.permeability` and a percolation term (water above 0.3 sinks at 0.08/day × permeability).
      Measuring first showed every site was marsh-wet most of the time (meadow 85% of hex-weeks), so each site
      got its soil: meadow and wood loam 0.3, hollow clay 0.05, chalk 1. Marsh-wet hex-weeks now: chalk 2%,
      meadow 29%, the hollow well over that (`site_water.spec.ts`). Harness: Stable on the same days (721,
      1176, 1085, 721); rewards now fit their site (all downland plants on chalk); waterlogging deaths fell
      from hundreds to near none outside the hollow. Juniper's reproduction need back to 0.6 (0.75 stopped
      it seeding on dry chalk). The meadow's two-year bird check is now the Song Thrush: it and the Blackbird
      share the haws, and which comes first varies.
- [x] The beaver (Castor fiber), placed once at the start of a site with running water (meadow, woodland,
      wetland; not the chalk pit, where rain sinks and no stream runs).
      Done (`beaver.rs`): the `beaver` command releases the site's one beaver where water runs on. Its dam holds
      what reaches it (no drainage, runoff pools), so water ends there: courses, traces and floating seed stop
      at the dam, whose pond becomes a strandline. In autumn and winter it fells the stoutest willow, birch,
      alder or hazel within a hex every 15 days: willow, alder and hazel are coppiced (cut to a tenth, they
      grow back), birch dies as dead wood. With nothing to eat for a year it leaves; the dam fails a year later.
      The hex card offers Beaver once a site, the lodge or dam has a map badge, Recent Events tell the
      fellings, and a "Keystone" lesson follows "Where the Water Goes" (not on chalk). Harness (releases
      by the most beaver food): Stable meadow 721, woodland 1085, wetland 1085, chalk 812; every goal done.
- [x] Codex entry for the beaver and its links. Done: a Mammals group; its partners are the willows, birches,
      alders and hazels it strips bark from (the engine's genera), seen on release and learned as it fells them.
- [x] Traces persist as watercourses drawn on the map, flowing or dry with the season.
- [x] Strandline: where a traced course ends, drift seed gathers, collectible once a season: seed of plants
      upstream, now and then a species from beyond the site.
      Done: `trace` and `strandline` are engine commands; the engine keeps charted hexes with the site, and
      projects each hex's `bed` (wet or dry), whether it is `running`, `charted`, and its `drift` seed.
      `useWatercourses` (out of SimulationView) draws charted courses (blue where flowing, a dotted dry bed
      beyond), badges strandlines with seed, and offers Strandline at a course's end: up to five drifted
      seeds, plus one from upstream on the brook and valley sites, once a season. A "Strandline" lesson
      follows "Where the Water Goes"; the chalk pit leaves it out (rain sinks, nothing floats). Harness:
      Stable 721, 1176, 1085, 812; the meadow and wood find their strandline on day 91, the hollow late
      (day 1715: its floating-seed plants already grow at the bottom).
- [x] Water carries seed: water-dispersed plants (marsh marigold, yellow flag, alder, meadowsweet, loosestrife)
      spread downstream along courses. Rust.
      Done, with water re-planned on the way (agreed: brook valleys). Courses follow the land, not seepage: from
      a hex wet enough to shed water (soil and standing ≥ 0.55) to its lowest hex neighbour (`water.rs`, the
      map's own hex grid), until nothing lies lower; the projection's `downhill` replaces `outflow`, and the
      trace reads it. Half a water-dispersed plant's seed rides the course and lodges at its end, marked
      `drift` (for the strandline). Fixed: seepage climbed slopes when the foot was wetter (now 10%, as
      capillary rise), and runoff vanished (now it runs down the course, pools where the land holds it, and
      leaves level ground). The meadow has a brook down its east side, the wood a stream down its middle.
      Harness: Stable meadow 721, woodland 721 (was 1176), wetland 1085, chalk 812 (was 721); every goal done.
- [x] Summers dry the soil hard everywhere and the brook is not much wetter than the slopes.
      Done: groundwater (`water.rs`, with hydrology and seepage moved out of `systems.rs`). Half the water that
      sinks below the soil recharges a site-wide store, scaled by the ground (clay passes little, chalk is an
      aquifer); 1.5% a day wells up in the lowest ground (below 70% of the site's relief), the lower the more.
      Midsummer of year two, low against high ground: meadow 0.97 / 0.38, wood 0.87 / 0.36, chalk 0.49 / 0.26
      (its foot runs in winter: a winterbourne). `site_water.spec.ts` checks the order (chalk driest, hollow
      wettest) and dry upper ground on chalk. Harness: Stable meadow 546 (was 721), woodland 1176, wetland
      1085, chalk 721; meadow drought deaths 285 (was 420); every goal done.
- [x] Restoration as a puzzle: each site's water layout (where the beaver goes, where water pools) decides what
      can grow where; the harness checks every site stays winnable whichever start hex the beaver gets.
      Done: the harness also plays each water site with the beaver at the lowest and the highest hex water runs
      on from; all reach Stable, and the choice matters (woodland 721 or 1085, hollow 721 or 1085).
- [x] Goals for water: "Where the Water Goes", "Keystone" and "Strandline" lessons (E1's plan).
- [x] A water mystery: left out (settled in E2). Every candidate either needed mechanics the game lacks (marsh
      plants arriving unsown from upstream) or could never be solved (seed spread always puts some plants in the
      wrong ground). The water lessons teach it instead.

### E3. File splits (no file over 500 lines)
- [x] `SimulationView.vue` (1720 → 499): cards and modals into components (`WorldOverviewCard`, `SiteMasthead`,
      `TimeCard`, `InterventionsCard`, `RecentEventsCard`, `RestorationCard`, `ToastList`, `ShiftModal`,
      `DigestModal`); logic into composables (`useSimulation` engine and loop, `useSiteSession` found/save/load/
      travel, `useHexSelection`, `useProgress` goals and stages, `useShift`, `usePouch`, `useMapHistory`,
      `useToasts`, `useEventFeed`, `useOptions`, `useWatching`, `useTimeLapse`). Dead code dropped: the unused
      `defineExpose`, `gameplay.difficulty`, fade styles.
- [x] `SimulationEngine.ts` (1093 → 479), `SpeciesDatabase.ts` (532 → 490).
- [x] Rust: `systems.rs` into `plants.rs`/`fauna.rs`, `world.rs` into `sync.rs`/`commands.rs`/`validation.rs`,
      `tests/ecology.rs` by topic. Every source file is now under 500 lines.
- [x] Checked by the full suite, both type checks, the browser (select, Listen goal and reward, Week digest,
      save/load, calm view) and an unchanged harness result.

### E decisions (settled 2026-09-30: both recommendations accepted)
1. Beaver placement: one free choice of hex at the start of a site.
2. Pointer: a pulsing ring on the control.

### E sizing and order

| Step | Layer | Size | Depends on |
|---|---|---|---|
| E1 goals that teach | TS + Vue | L | – |
| E2 water and beaver | Rust + TS + Vue | XL | E1 (its goals) |
| E3 file splits | refactor | M | alongside E1/E2 |

## Milestone F: a loop that keeps rewarding

Found in the ten-year harness (2026-10-01):
- Rewards come in a burst: 4–5 on day 7 and 13–14 by day 35. After that they thin out, and the last goal comes
  between day 497 and day 1197, so years 3–10 have none.
- Every reward is a seed packet, and some are species that do not belong: Scots pine, juniper and yew on the
  meadow; bracken and beech in the wetland.
- Stages reached together are announced as one. The meadow and the chalk pit go Degraded → Birds → Stable
  without a word about Pioneers or Pollinators.
- Once a site is Stable, nothing can go wrong there.

Ideas taken from other games:
- Civilization: overlapping timers, and rewards that are new abilities.
- Cities: Skylines: the simulation picks the next problem, and milestones open up new land.
- Civilization VII: an age ends properly, with a conclusion.

Causes in the code:
- `goalsStore.evaluate` checks every open goal, not only the current goal and the Later list. Goals the player
  has never been shown complete on their own, several at once.
- `advance` can climb several stages in one survey (its `while` loop), and `reportSite` announces and rewards
  only the last of them.
- `rewardSpecies` ranks missing species by how many hexes they tolerate (`habitatFit`). That says nothing about
  whether they belong in the site's habitat. When nothing fits, it falls back to catalogue order.

### F1. Pacing: one completion at a time
- [x] A goal completes only once it is offered (the current goal or the Later list); the rest wait their turn.
      A goal already met when offered completes at the next check, one per check, so a burst becomes a sequence.
      Done: `goalsStore.evaluate` reads every goal's progress but completes at most one offered goal
      (`LATER_SHOWN` = 4, shared with `GoalsPanel`). Cost found: on the chalk all five offered goals can be slow
      (New Blood waits on a crossed seedling), so goals already met wait 378 days and then come 8 days running;
      days to Stable 721 → 812. Changed (decision 1 revisited 2026-10-02): offered goals first, any met goal
      otherwise, still one per check. Chalk Stable 721 again, at most 3–5 a week, no backlog.
- [x] Every stage reached is announced and rewarded, in order, even when several are reached in one survey.
      Done: `advance` climbs one stage per survey; the meadow now tells Pioneers (day 231), Pollinators (238),
      Birds (245).
- [x] Later goals follow plant cycles, so the next one is always days away: the first seedling of a sown plant,
      the first ripe seed of a plant you raised, a tagged plant's first winter, a cross's seedling flowering.
      Done: Full Circle (a plant you sowed sets seed), Next Generation (a followed plant has a seedling), A Year
      On (a sown plant alive a year on), Second Generation (a crossed seedling sets seed). In the harness they
      land around days 250–550 and 800–1550.
- [x] Harness: rewards per week (at most 2), the longest gap between rewards in years 1–3, and the day of the
      last goal on each site. Done: the harness checks goals daily, as the game does, and reports `pacing`.
      Before F1: most in a week 3–5 (5 on day 7 alone), longest wait 261–534 days, last goal day 973–1351.
      After (final rule): 5/5/5/3, 252–406, 1197–1715. Not met: at most 2 a week. The first lessons are the player's own
      actions in the first days, now one a day; the waits of 250–400 days in year 1–2 are what F2/F5 should fill.

### F2. Rewards that open something new
- [x] Reward species must belong to the site: rank by the share of the site they fit, weighted by the site's
      habitat in the catalogue. No fallback to catalogue order; no reward is better than a wrong one.
      Done (`rewardSpecies` takes the site's habitat): meadow and chalk take grassland plants and shrubs (their
      hedges and scrub; no trees of the wood), the woodland temperate forest, the wetland wetland and grassland
      (its wet margins; the catalogue has only 9 wetland plants, and wetland alone left 23 of 25 rewards empty).
      `stageNeed` now looks to the first need ahead, so a bare site is steered to flowers: without it the
      meadow's first rewards were shrubs, it had one pollinator kind at the end of year 1, and Stable slipped
      to day 721.
- [x] Each stage gives a new action instead of seed (see decision 2). Done as specified below (Rust
      `management.rs`, tests in `tests/management.rs`; `game/tools.ts`; tools follow from the stages reached, so
      old saves have them; hex card entries with their own icons; checked in the browser). Spec:
      - Unlocks belong to the player (profile), not the site: an action learned stays learned everywhere.
        The hex card shows an action once it is unlocked; reaching the stage says what it opens.
      - Pioneers → **Coppice** (Rust `coppice`): every coppicing stem in the hex (willow, alder, hazel, oak,
        ash) is cut to the stump (the beaver's `STUMP`) and grows back; each leaves dead wood. Light reaches the
        ground again. Nothing to cut: "Nothing here grows back from the stump".
      - Pioneers → **Hay cut** (Rust `hay_cut`): grasses and herbs cut back to 30% of their biomass, flowers
        lost (flowering → vegetative), woody seedlings killed (scrub kept off), the cut hay takes nutrients away
        (soil −0.03). Cut after seed set and the meadow keeps its flowers; cut in flower and it loses a year.
      - Pollinators → **Moth trap** (TS, like Listen): records the moths in the hex and around as seen; the
        catalogue's three moths are otherwise never seen. Learned: moths pollinate at night.
      - Birds → **Nest box** (Rust `nest_box`, one per hex): counts as a nesting host for the birds that nest
        in holes (blue tit, great tit, nuthatch: `nestsInBoxes` on their fauna definition), as an old oak does.
      - Tests: each command (Rust); the unlock and its card entry (TS).
- [x] Reaching Stable unlocks the next site and brings seed from the player's own plants there, carrying its
      origin (the common garden already reads seed origin). Done: `save_seed` (Rust, `saveSeed` sync) takes 3
      seeds of each of the 3 commonest kinds set on the site from its seed bank. Harness keepsakes: meadow Goat
      Willow, Spanish Bluebell, Bluebell; chalk Bird's-foot Trefoil, Juniper, Wild Thyme.
- [x] Harness: the share of reward species suited to the site's habitat (target 100%); one new action per stage.
      100% holds by construction (`seed_economy.spec`); tools per stage in `profile.spec`. Days to Stable after
      F2: meadow 455 (E: 721; F1: 546), woodland 1176, wetland 1085, chalk 721. Empty rewards: meadow 0,
      woodland 10 (its 25 forest plants run out late), wetland 1, chalk 0.

### F3. The land says what it lacks (like the Cities: Skylines demand bars)
- [x] The Restoration card names the one or two biggest gaps the survey can measure, each with the action that
      fixes it: nothing in flower early or late in the year; no fruit in autumn for birds; no dead wood for
      fungi; seed that cannot reach part of the site; ground too wet or too dry for what grows there.
      Done (`game/lacks.ts`): bare ground beyond seed, struggling plants (a quarter of planted hexes or more), a
      season with nothing in flower for insects (only seasons something in the catalogue flowers in: nothing
      flowers in autumn), no food for birds. The next stage's need comes first. Dead wood left out: the player
      has no way to make it yet (F4's coppicing could).
- [x] Gaps are computed from the survey, never written per site.
- [x] Tests: each gap from a hand-built world. The harness logs the gaps each year; they should change as the
      site develops. Done (`lacks.spec`, `earlyLacks` and yearly `lacks` in the harness): every site starts
      with bare ground beyond seed (closed by day 28–91); struggling ground appears around day 182 on woodland,
      wetland and chalk and clears. A first version named autumn flowers and any struggling hex every year on
      every site; fixed as above.

### F4. Success makes the next problem
- [x] Succession conflicts become events the player can act on: shrubs shading out a flower-rich hex, one
      species taking over a hex, the beaver's pond drowning planted ground, a closing canopy ending the wood's
      spring flowers. Each comes with a remedy from real restoration practice: a hay cut for meadows, coppicing
      for woods (a new Rust intervention).
- [x] Stable can be lost, but only to a named event with a remedy, such as a drought year, an invasive plant
      arriving upstream or a dam failing. The existing rare events supply these.
- [x] Harness: the scripted player answers each conflict. A run that does not answer them drifts measurably,
      so the remedy matters.

- [ ] Woodland and wetland: "taking over" (7–20 hexes) has no remedy that works, so tending makes no difference.

Status (2026-10-02): built as specified (conflicts on the card and as toasts, Stable can be lost, drought year,
hawthorn coppices, the harness answers conflicts and runs each site left alone too), but it does not work yet:
- The remedies change nothing: about 450 hay cuts and coppicings leave the meadow at 26 scrub hexes, the same
  as left alone; year-9 plant kinds 32 vs 29 (meadow), 27 vs 29 (woodland). Conflicts count plants, and the
  remedies take biomass and seedlings only.
- Stable is never lost, answered or not, in ten years on any site.
- Root cause: shrubs cast no shade. `canopy` is tree biomass only (`systems.rs`), and a plant's light is cut by
  canopy alone, so scrub never harms a meadow, "shade" never fires, and coppicing it cannot help.
- Meadow Stable 455 → 721 in both runs: a drought year in its first summer (tick 90) held Pioneers back to day
  273. Seeded chance, not the remedies.
Re-plan proposed to the user before going on.

Re-plan carried out (2026-10-02, all four accepted): shrubs cast shade (`shrub_cover`, twice a tree's per unit
of biomass, on the ground layer only); coppice cuts shrubs too; the hay cut leaves a fixed stubble (tall plants
lose most) and takes woody plants under a quarter of full size; scrub is measured by shrub cover and taking over
by weight; no drought year in a site's first two years. Result, answered vs left alone (year 9):
- The remedies now work on the conflicts: meadow scrub 0 vs 36 of 36 hexes, chalk 0 vs 26; shade 0 vs 1 and 4.
- But nothing downstream differs: plant kinds 27 vs 27 (meadow), 26 vs 28 (chalk); Stable never lost in either.
  Stable asks for 8 plant kinds, 2 pollinators and 2 birds; restored sites hold 26–32 kinds, so scrub over a
  whole meadow does not threaten it.
- Days to Stable back to F2: meadow 455, woodland 1176, wetland 1085, chalk 721.
- The woodland's and wetland's "taking over" (16 and 14 hexes) has no remedy in use.
Not done: the success bar ("answered sites measurably beat sites left alone; a neglected site can lose Stable")
is not met. What Stable should ask of a site is the user's call.

Stable = the site is still its habitat (user's choice, 2026-10-02): Stable also needs 60% of hexes in the
site's own habitats (meadow and chalk: meadow, dry grassland; woodland: woodland, scrub; wetland: wetland, open
water, meadow, willow carr). A hex is scrub by shrub cover (a third or more), not by counting bushes. Result:
- Neglect now shows: year-9 meadow 0% its own habitat (35 of 36 hexes scrub), chalk 28%.
- But the answered meadow and chalk still lose Stable at the same time as the neglected ones. Even a whole
  hay cut every year (323 cuts) plus winter coppicing falls short on "meadow ground" at almost every season
  change from day 994 on.
- Root cause: woody plants grow to full size in about a year (growth is a fixed daily amount, hazel ~300 days
  from seedling to full; a real one takes 5–10 years). A coppiced stool closes over in one growing season and
  outgrows the hay cut's reach. No remedy keeps up.
- Wetland: willow carr counted as wetland, Stable 2702 → 1624; still slower than F2's 1085.
Re-plan proposed to the user: realistic woody growth.

**Plan (2026-12-28, approved and done): shrubs grow at their real speed**

Cause: `WOODY_COMPRESSION` (A1.0) speeds up growth, maturity and lifespan of trees and shrubs five times. A shrub
passes a quarter of its full size, beyond the yearly hay cut, within weeks.
Change: shrub growth leaves the compressed clock. Trees keep it (an oak would need about 80 years), and so do
maturity and lifespan, so shrubs still flower and fruit within a session.

Tried in a throwaway copy, ten years, one seed per site. Seasons Stable, and scrub hexes of 36 in the last year:

| Shrub growth | Meadow tended | Meadow alone | Chalk tended | Chalk alone | First Stable: meadow, chalk, woodland, wetland |
|---|---|---|---|---|---|
| 5× (now) | 9, lost | 7, lost, 36 | 11, lost | 11, lost, 26 | 455, 721, 1260, 1624 |
| 2× | 22, lost once | 9, lost, 35 | 31, kept | 11, lost, 24 | 455, 812, 1442, 1260 |
| **1×** | **35, kept** | **16, lost, 28** | **28, kept** | **12, lost, 23** | **455, 1085, 1624, 1085** |
| 1×, trees too | 35, kept | 13, lost, 33 | 28, kept | 12, lost, 23 | 455, 1085, 1806, 1085 |

- [x] 1. `SpeciesDataAdapter`: the compressed clock applies to growth for trees only; rebuild `catalogue.json`.
- [x] 2. A test that fails today: hawthorn seedlings are still small enough for the hay cut after a year.
- [x] 3. Playthroughs with three seeds per site. Bar: tended meadow and chalk keep Stable, left alone they lose it, and
      the beaver runs still reach Stable. If a seed fails, stop and re-plan.
- [x] 4. All checks (Vue, core, restoration), then look at both games in the browser.
- [x] 5. Results here, and tick F4.

Cost: chalk reaches Stable about a game year later, and so does the woodland.
Not covered: "taking over" in the woodland and wetland still has no remedy, so tending makes no difference there.

Result (2026-12-28), three seeds per site: the bar is met.

| Seed | Meadow tended / alone | Chalk tended / alone | First Stable: meadow, chalk, woodland, wetland |
|---|---|---|---|
| site's own | kept / lost | kept / lost | 455, 1085, 1624, 1085 |
| +101 | kept / lost | kept / lost | 721, 721, 1806, 1085 |
| +202 | kept / lost | kept / lost | 721, 546, 1806, 1085 |

All six beaver runs reach Stable. Tests: 221 Vue, all core, nine restoration. Both games opened in Chrome: two years played in
the Vue game; the 3D game built for the web, loaded and ran 24 days. Not run: the native 3D app and the Bevy crate's tests.

Spec (2026-10-02):
- `game/conflicts.ts`, read from the map like `lacks`:
  - **Scrub** (grassland sites): a hex where trees and shrubs are a third or more of its plants. Remedy: cut
    hay while they are seedlings, coppice once grown.
  - **Taking over**: one species makes up three quarters of a hex of 8 plants or more. Remedy: cut hay
    (grassland sites), coppice (woodland).
  - **Shade**: half or more of a hex's grasses and herbs held back by shade. Remedy: coppice.
  - **Drowning**: half or more of a hex's plants waterlogged. Remedy: sow what stands water (yellow flag,
    marsh marigold, purple loosestrife).
  The Restoration card shows the worst one under the gaps; a toast says when one first appears.
- Hawthorn (Crataegus) joins the coppice genera: it regrows from the stump, as in a laid hedge.
- Stable can be lost: after Stable, two season changes in a row that fall short return the site to Birds. The
  message names what fell short and why: a hazard this year if there was one, else the worst conflict. Stable
  must then be held for 4 season changes again; the ending is told only the first time.
- Hazards: a **drought year** (new rare event, Rust: a summer drought over the whole site for 60 days) and the
  beaver's dam failing (exists). An invasive species is left out: the catalogue has none, and adding one
  (Himalayan balsam along the water) is catalogue work of its own.

### F5. A site that ends well
- [x] Reaching Stable concludes the site: a summary of its history from the journal (first sowing, firsts,
      tagged lives, the beaver), the survey then and now, and the way on to the next site.
      Done (`game/siteEnding.ts`, shown in the digest modal after any week's digest): when you came and now
      (animals counted over the remembered seasons, as Stable judges them; a winter survey alone said "no
      birds"), plants sown and still growing with the oldest, crosses, firsts noted here, the beaver, the
      keepsake, and the next site. `SiteProgress.first` keeps the first survey (older saves start it at their
      next survey).
- [x] After Stable the site stays open for experiments (common garden, crosses), with its goals done.
      Nothing closes a site; the ending says so.
- [x] Harness: days to Stable on each site no worse than E. Meadow 455, woodland 1176, wetland 1085, chalk
      721 (E: 721, 1176, 1085, 721). The harness logs each site's ending.

### F decisions (settled 2026-10-01: all three recommendations accepted)
1. Goal choice: a strict sequence, or 2–3 goals offered at once? Recommendation: keep E1's current goal plus
   the Later list, and only let offered goals complete. Revisited 2026-10-02 after F1's harness: offered goals
   first, any met goal when none is ready, one per check.
2. Stage rewards: Pioneers → hay cut and coppicing (the F4 remedies); Pollinators → a moth trap (the
   catalogue's three moths are otherwise never seen) and a pollinator view; Birds → nest boxes; Stable → the
   next site plus your own seed.
3. Can Stable be lost? Recommendation: yes, but only to a named event with a remedy, never silently.

### F sizing and order

| Step | Layer | Size | Depends on |
|---|---|---|---|
| F1 pacing | TS + Vue | M | – |
| F3 land lacks | TS + Vue | M | – |
| F2 rewards | TS + Vue, Rust for new actions | L | F1 |
| F5 ending | Vue | M | F1 |
| F4 conflicts | Rust + TS + Vue | XL | F2 (its remedies) |

F1 and F3 first: small, and the harness measures them. F4 last: it needs F2's remedies.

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
