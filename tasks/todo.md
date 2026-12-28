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

Milestones A to E are finished: `tasks/archive/2026-12-28-todo.md`.

- [ ] Follow-ups noted in Milestone B; check that each is still open before starting it:
  - goals are per world and generic; a profile reset ("new journey") has no button;
  - the moisture overlay does not distinguish ponds;
  - alder fixes nitrogen but does not enrich the soil;
  - the map does not show which hexes are cut off; a hint on the hex card ("no way in for butterflies") would help;
  - a water or soil mystery, and clues that wait for a season unsolved;
  - the ancient seed could favour the site's own flora.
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

- [x] Woodland and wetland: "taking over" needs a remedy that works in full hexes (done 2026-12-28, plan below).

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

**Plan (2026-12-28, approved and done): sowing clears its own patch**

Cause: common grass (woodland, from year 1), white clover, nettle and marsh marigold fill hexes up to the limit of 64 plants.
The card advises "sow other plants of the wood floor among it", but a full hex refuses the seed ("There is no room for another
plant here"). The scripted player also never tried that advice. While there is room, it does help.
Change: sowing in a full hex first removes the smallest untagged plant of the hex's commonest kind, as a warden scrapes a
patch before sowing.

Tried in throwaway copies, ten years, three seeds (site's own / +101 / +202). Hexes taken over in the last year, of 36:

| Player | Woodland | Wetland |
|---|---|---|
| Does nothing about it (now) | 15 / 20 / 17 | 9 / 7 / 9 |
| Sows other ground plants while there is room | 2 / 7 / 5 | 5 / 2 / 9 |
| Hay cut in the wetland | not tried | 7 / 4 / 5 |
| **Clears a patch and sows** | **3 / 0 / 0** | **0 / 0 / 0** |
| Clears, sows and cuts hay | not tried | 0 / 2 / 0 |

Meadow and chalk with the same change: Stable on the same days, never lost, no hex taken over in the last year.

- [x] 1. A core test that fails today: sowing in a full hex succeeds, the hex stays at its limit, the commonest kind loses one
      plant, and a tagged plant is never removed.
- [x] 2. `commands.rs`: the "plant" command clears the patch.
- [x] 3. Words: the planting message names what was cleared; the conflict text fits the wetland, which now reads "wood floor".
- [x] 4. Playthroughs: the scripted player sows where a plant takes over. Bar, three seeds per site: 5 hexes or fewer taken over in
      the last year in the woodland and wetland, at least 7 left alone, and meadow and chalk still keep Stable. If a seed
      fails, stop and re-plan.
- [x] 5. All checks (Vue, core, restoration), both games in the browser, results here.

Cost: 150–420 sowings per site in ten years. In two of three seeds the wetland reached Stable later (day 1533 and 1176 instead of
1085), with or without clearing. Takeovers can still flare for a year (up to 9 hexes) before sowing pushes them back.
Not covered: a takeover never costs a site Stable, tended or not. It only shows on the card.

Result (2026-12-28), three seeds per site: the bar is met.

| Seed | Woodland taken over, tended / alone | Wetland taken over, tended / alone | First Stable, tended: woodland, wetland |
|---|---|---|---|
| site's own | 3 / 15 | 0 / 9 | 1624, 1533 |
| +101 | 0 / 20 | 0 / 7 | 1806, 1176 |
| +202 | 0 / 17 | 0 / 9 | 1806, 1085 |

Tended meadow and chalk keep Stable in all seeds, with days and numbers unchanged; there the card still advises hay, so the
scripted player does not sow against a takeover. All 18 beaver runs reach Stable. Tests: 222 Vue, all core, nine restoration.
In Chrome: sowed in a full meadow hex (day 810) with the real buttons, and it stayed at 64 plants; the 3D game loads and
runs, but sowing in a full hex was not tried there. Also fixed: a type error in `shrub_growth.spec.ts`.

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
