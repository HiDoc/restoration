import { speciesInfo } from './speciesInfo'
import { STARTING_MEADOW } from './startingMeadow'
import { STARTER_SEEDS } from './seeds'
import { describeHex, type Habitat, type HexState } from './hexDescription'

/** What a site counts as restored. */
export interface SiteTargets {
  /** Share of hexes holding a real patch of plants. */
  cover: number
  plantKinds: number
  pollinatorKinds: number
  birdKinds: number
}

export interface Site {
  id: string
  name: string
  blurb: string
  /** The habitat the site is built around, pictured on its card. */
  habitat: Habitat
  /** The lie of the land (see `elevationOf`); unset is flat ground. */
  world: { width: number; height: number; seed: number; terrain?: 'basin' | 'slope' | 'brook' | 'valley' }
  /** Starting ground, applied to every hex. */
  conditions?: { moisture?: number; pollution?: number; nutrients?: number; permeability?: number }
  /** The ground's typical soil pH; hexes vary a little around it. */
  soilPh: number
  /** Plants already growing in the centre when the site is founded. */
  established: string[]
  /** Seeds the player gets the first time they arrive. */
  starterSeeds: Record<string, number>
  targets: SiteTargets
  unlocks?: string
}

export const SITES: Site[] = [
  {
    id: 'meadow',
    name: 'The Old Meadow',
    habitat: 'meadow',
    blurb: 'A grazed-out pasture with one surviving patch of grass, clover and bluebells under a few hawthorns.',
    world: { width: 6, height: 6, seed: 12345, terrain: 'brook' },
    soilPh: 6.5,
    established: STARTING_MEADOW,
    // Loam: drains, but stays damp through winter.
    conditions: { permeability: 0.3 },
    starterSeeds: STARTER_SEEDS,
    targets: { cover: 0.5, plantKinds: 8, pollinatorKinds: 2, birdKinds: 2 },
    unlocks: 'woodland',
  },
  {
    id: 'woodland',
    name: 'Felled Wood',
    habitat: 'woodland',
    blurb: 'Clear-felled twenty years ago. Bracken took the ground; a few old oaks and birches still stand.',
    world: { width: 6, height: 6, seed: 2718, terrain: 'valley' },
    // Light, sandy loam under the oaks: drains, but holds enough for them.
    conditions: { moisture: 0.55, nutrients: 0.4, permeability: 0.3 },
    // Oak and bracken litter over sandy ground keeps it acid.
    soilPh: 5.6,
    established: ['bracken_fern', 'english_oak', 'silver_birch', 'hazel'],
    starterSeeds: { sessile_oak: 2, primrose: 3, wood_anemone: 3, bramble: 3 },
    targets: { cover: 0.6, plantKinds: 10, pollinatorKinds: 2, birdKinds: 4 },
    unlocks: 'wetland',
  },
  {
    id: 'wetland',
    name: 'Wet Hollow',
    habitat: 'wetland',
    blurb: 'A basin drained for grazing. Ditches choked long ago, and rain gathers on its floor again each winter.',
    world: { width: 6, height: 6, seed: 1618, terrain: 'basin' },
    // Clay holds the water that gathers in the hollow.
    conditions: { moisture: 0.35, nutrients: 0.55, permeability: 0.05 },
    // Groundwater through the basin's clay keeps the floor near neutral.
    soilPh: 6.8,
    established: ['grey_willow', 'downy_birch', 'meadowsweet', 'marsh_marigold', 'common_grass'],
    starterSeeds: { yellow_flag: 3, alder: 2, purple_loosestrife: 3, cuckooflower: 3 },
    targets: { cover: 0.5, plantKinds: 8, pollinatorKinds: 2, birdKinds: 3 },
    unlocks: 'chalk',
  },
  {
    id: 'chalk',
    name: 'Chalk Pit',
    habitat: 'dry_grassland',
    blurb: 'A quarry cut into the side of the downs and left sixty years ago. Thin soil over white chalk; fescue, thyme and a few junipers cling on.',
    world: { width: 6, height: 6, seed: 1414, terrain: 'slope' },
    // Chalk drains fast and holds few nutrients.
    conditions: { moisture: 0.35, nutrients: 0.2, permeability: 1 },
    // Calcium carbonate keeps the soil alkaline.
    soilPh: 7.8,
    established: ['common_grass', 'quaking_grass', 'wild_thyme', 'birds_foot_trefoil', 'juniper'],
    starterSeeds: { horseshoe_vetch: 3, kidney_vetch: 3, marjoram: 3, cowslip: 3 },
    targets: { cover: 0.5, plantKinds: 10, pollinatorKinds: 3, birdKinds: 2 },
  },
]

/**
 * The lie of a site's land, as the engine's elevation of each hex (0 low, 1 high). Water runs to the lowest hex
 * around, so the shape decides where it gathers:
 * - slope: a hillside falling from the top row to the bottom;
 * - brook: a vale whose brook runs down its east side to the bottom corner;
 * - valley: a stream down the middle, falling from top to bottom;
 * - basin: a hollow, its floor in the middle.
 */
export function elevationOf(site: Site): ((x: number, y: number) => number) | undefined {
  const { width, height } = site.world
  // How far down the land is towards its bottom row, 1 at the top.
  const fall = (y: number) => 1 - y / (height - 1)
  // Porous chalk on a hillside: rain sinks or runs downhill, and even the foot stays above flat ground.
  if (site.world.terrain === 'slope') return (_, y) => 1 - 0.3 * (1 - fall(y))
  if (site.world.terrain === 'brook') return (x, y) => 0.35 + 0.3 * (1 - x / (width - 1)) + 0.15 * fall(y)
  if (site.world.terrain === 'valley') {
    const floor = Math.floor((width - 1) / 2)
    return (x, y) => 0.35 + 0.3 * Math.abs(x - floor) / Math.max(floor, width - 1 - floor) + 0.15 * fall(y)
  }
  if (site.world.terrain !== 'basin') return undefined
  const [cx, cy] = [(width - 1) / 2, (height - 1) / 2]
  const distance = (x: number, y: number) => Math.hypot(x - cx, y - cy)
  // The hexes nearest the middle form the floor at height 0, a true hollow that holds its water.
  const floor = distance(Math.floor(cx), Math.floor(cy))
  const rim = distance(0, 0)
  return (x, y) => (distance(x, y) - floor) / (rim - floor)
}

/** Hexes' soil pH: the site's own, each hex off it by up to PH_SPREAD, the same every time the site is founded. */
const PH_SPREAD = 0.3
export function phOf(site: Site): (x: number, y: number) => number {
  return (x, y) => {
    // A small integer hash of the site seed and the hex, mapped to [-1, 1].
    let h = (site.world.seed ^ Math.imul(x + 1, 73856093) ^ Math.imul(y + 1, 19349663)) >>> 0
    h = Math.imul(h ^ (h >>> 15), 2246822519) >>> 0
    return Math.round((site.soilPh + ((h % 2001) / 1000 - 1) * PH_SPREAD) * 10) / 10
  }
}

export const siteById = (id: string) => SITES.find(site => site.id === id)

/** What a site's map holds now. */
export interface SiteSurvey {
  hexes: number
  coveredHexes: number
  plantKinds: number
  pollinatorKinds: number
  birdKinds: number
  /** Share of hexes that still read as the site's own habitat. */
  habitatShare: number
}

/** The hex habitats that belong to a site's habitat: a wet hollow holds wet meadow on its slopes and willow carr
 * on its floor, and a young wood the scrub it regrows through. A meadow under scrub is a meadow lost. */
const HOLDS: Record<Habitat, Habitat[]> = {
  meadow: ['meadow', 'dry_grassland'],
  dry_grassland: ['dry_grassland', 'meadow'],
  woodland: ['woodland', 'scrub'],
  wetland: ['wetland', 'open_water', 'meadow', 'scrub'],
  scrub: ['scrub', 'woodland'],
  open_water: ['open_water', 'wetland'],
  blighted: ['blighted'],
  bare: ['bare'],
}
/** Share of the site that must still be its own habitat for it to count as stable. */
const HABITAT_HELD = 0.6
const HABITAT_WORDS: Partial<Record<Habitat, string>> = { meadow: 'meadow', dry_grassland: 'grassland', woodland: 'woodland', wetland: 'wetland' }

interface SurveyedHex extends HexState {
  species: { size: number; forEach(fn: (plant: { speciesId: string; phenologyStage?: string; limit?: string }) => void): void }
  fauna?: Record<string, number>
}

// A hex counts as covered once it holds a patch, not a lone seedling.
const PATCH = 3

export function surveySite(chunks: Iterable<SurveyedHex>, habitat: Habitat): SiteSurvey {
  const plants = new Set<string>()
  const animals = new Set<string>()
  let hexes = 0
  let coveredHexes = 0
  let held = 0
  for (const chunk of chunks) {
    hexes += 1
    if (chunk.species.size >= PATCH) coveredHexes += 1
    if (HOLDS[habitat].includes(describeHex(chunk).habitat)) held += 1
    chunk.species.forEach(plant => plants.add(plant.speciesId))
    Object.entries(chunk.fauna ?? {}).forEach(([id, count]) => count >= 1 && animals.add(id))
  }
  const birds = [...animals].filter(id => speciesInfo(id).kind === 'bird').length
  return { hexes, coveredHexes, plantKinds: plants.size, pollinatorKinds: animals.size - birds, birdKinds: birds, habitatShare: hexes ? held / hexes : 0 }
}

/** How far a site has come: reached stages stay reached; `heldSeasons` counts toward stability. */
export interface SiteProgress {
  stage: number
  heldSeasons: number
  /** The most pollinator and bird kinds seen in each of the last three seasons, this season first. */
  recent?: Array<{ pollinatorKinds: number; birdKinds: number }>
  /** The site as first surveyed, for the story told when it is restored. */
  first?: SiteSurvey
  /** Season changes in a row a stable site has fallen short; two and it is stable no more. */
  shortSeasons?: number
  /** Whether it has ever been restored, so its story is told once. */
  restored?: boolean
}

interface Stage {
  title: string
  /** Whether the survey meets this stage's target. */
  met: (survey: SiteSurvey, targets: SiteTargets) => boolean
  /** The target in words, with where the map stands now. */
  goal: (survey: SiteSurvey, targets: SiteTargets, progress: SiteProgress) => string
}

const needed = (survey: SiteSurvey, targets: SiteTargets) => Math.ceil(targets.cover * survey.hexes)
const kinds = (n: number, what: string) => `${n} ${n === 1 ? 'kind' : 'kinds'} of ${what}`

// Seasons in a row the whole community must hold before a site counts as stable.
export const STABLE_SEASONS = 4
/** Season changes in a row a stable site may fall short before it is stable no more. */
const LOST_AFTER = 2

export const STAGES: Stage[] = [
  { title: 'Degraded', met: () => true, goal: () => '' },
  {
    title: 'Pioneers',
    met: (s, t) => s.coveredHexes >= needed(s, t),
    goal: (s, t) => `Plants established in ${needed(s, t)} hexes (${s.coveredHexes} now)`,
  },
  {
    title: 'Pollinators',
    met: (s, t) => s.pollinatorKinds >= t.pollinatorKinds,
    goal: (s, t) => `${kinds(t.pollinatorKinds, 'pollinator')} visiting (${s.pollinatorKinds} now)`,
  },
  {
    title: 'Birds',
    met: (s, t) => s.birdKinds >= t.birdKinds,
    goal: (s, t) => `${kinds(t.birdKinds, 'bird')} living here (${s.birdKinds} now)`,
  },
  {
    title: 'Stable',
    met: (s, t) => STAGES.slice(1, 4).every(stage => stage.met(s, t)) && s.plantKinds >= t.plantKinds && s.habitatShare >= HABITAT_HELD,
    goal: (s, t, p) =>
      `${kinds(t.plantKinds, 'plant')} (${s.plantKinds} now), ${Math.round(HABITAT_HELD * 100)}% of the land its own habitat (${Math.round(s.habitatShare * 100)}% now) and everything above, held through ${STABLE_SEASONS} season changes (${p.heldSeasons} so far)`,
  },
]

export const STABLE = STAGES.length - 1

/** What the stages ahead ask of the plants first: flowers for pollinators, then food and shelter for birds. A site
 * still bare is steered to flowers too, so pollinators come in time to hold the land stable. */
export function stageNeed(stage: number): 'pollinators' | 'birds' | undefined {
  const NEEDS = { Pollinators: 'pollinators', Birds: 'birds' } as const
  const ahead = STAGES.slice(stage + 1).find(next => next.title in NEEDS)
  return ahead && NEEDS[ahead.title as keyof typeof NEEDS]
}

/** Seasons over which an animal kind counts as living here: this one and the two before, so it must be seen every
 * year (a winter without pollinators passes; a year without them does not). */
const MEMORY_SEASONS = 3

/** A survey with its animals counted over the remembered seasons, as stability judges them. */
export function overYear(survey: SiteSurvey, recent: SiteProgress['recent'] = []): SiteSurvey {
  return {
    ...survey,
    pollinatorKinds: Math.max(survey.pollinatorKinds, ...recent.map(season => season.pollinatorKinds)),
    birdKinds: Math.max(survey.birdKinds, ...recent.map(season => season.birdKinds)),
  }
}

/**
 * The next progress for a survey. Stages are reached in order, at most one per survey so each is told and
 * rewarded on its own; stability is judged only when a season turns,
 * and a season that falls short starts the count again. Animals seen in recent seasons count as living here:
 * pollinators pass the winter as eggs and pupae, and birds wander, so a winter survey alone would find none.
 */
export function advance(progress: SiteProgress, survey: SiteSurvey, targets: SiteTargets, seasonTurned: boolean): SiteProgress {
  let { stage, heldSeasons, shortSeasons = 0 } = progress
  const [current = { pollinatorKinds: 0, birdKinds: 0 }, ...earlier] = progress.recent ?? []
  let recent = [
    { pollinatorKinds: Math.max(current.pollinatorKinds, survey.pollinatorKinds), birdKinds: Math.max(current.birdKinds, survey.birdKinds) },
    ...earlier,
  ]
  const year = overYear(survey, recent)
  if (stage < STABLE - 1 && STAGES[stage + 1].met(year, targets)) stage += 1
  if (seasonTurned) {
    if (stage === STABLE) {
      // A stable site can slip back: two season changes in a row short of what made it stable.
      shortSeasons = STAGES[STABLE].met(year, targets) ? 0 : shortSeasons + 1
      if (shortSeasons >= LOST_AFTER) [stage, heldSeasons, shortSeasons] = [STABLE - 1, 0, 0]
    } else if (stage === STABLE - 1) {
      heldSeasons = STAGES[STABLE].met(year, targets) ? heldSeasons + 1 : 0
      if (heldSeasons >= STABLE_SEASONS) stage = STABLE
    }
    recent = [{ pollinatorKinds: survey.pollinatorKinds, birdKinds: survey.birdKinds }, ...recent].slice(0, MEMORY_SEASONS)
  }
  return { stage, heldSeasons, recent, first: progress.first ?? survey, shortSeasons, restored: progress.restored || stage === STABLE }
}

/** What a site falls short of for stability, in words ("pollinators", "kinds of plant"); empty when it holds. */
export function shortfall(survey: SiteSurvey, targets: SiteTargets, habitat: Habitat): string[] {
  const short: Array<[boolean, string]> = [
    [!STAGES[1].met(survey, targets), 'plant cover'],
    [!STAGES[2].met(survey, targets), 'pollinators'],
    [!STAGES[3].met(survey, targets), 'birds'],
    [survey.plantKinds < targets.plantKinds, 'kinds of plant'],
    [survey.habitatShare < HABITAT_HELD, `${HABITAT_WORDS[habitat] ?? 'its own'} ground`],
  ]
  return short.filter(([missing]) => missing).map(([, what]) => what)
}
