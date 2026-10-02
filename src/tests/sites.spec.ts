import { describe, expect, it } from 'vitest'
import { advance, elevationOf, shortfall, siteById, SITES, STABLE, STABLE_SEASONS, STAGES, surveySite, type SiteProgress, type SiteSurvey } from '@/game/sites'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry'

const targets = { cover: 0.5, plantKinds: 3, pollinatorKinds: 1, birdKinds: 1 }
const survey = (s: Partial<SiteSurvey>): SiteSurvey => ({ hexes: 4, coveredHexes: 0, plantKinds: 0, pollinatorKinds: 0, birdKinds: 0, habitatShare: 1, ...s })
const thriving = survey({ coveredHexes: 2, plantKinds: 3, pollinatorKinds: 1, birdKinds: 1 })

describe('restoration sites', () => {
  it('use only real species and unlock sites that exist', () => {
    const registry = SpeciesRegistry.getInstance()
    for (const site of SITES) {
      for (const id of [...site.established, ...Object.keys(site.starterSeeds)]) expect(registry.getSpecies(id), id).toBeDefined()
      if (site.unlocks) expect(SITES.map(s => s.id)).toContain(site.unlocks)
    }
  })

  it('survey patches, plant kinds, animals by group, and how much is still the site’s habitat', () => {
    const hex = (plants: string[], fauna: Record<string, number> = {}, shrubCover = 0) => ({ biomeState: { shrubCover }, species: new Map(plants.map((speciesId, i) => [String(i), { speciesId }])), fauna })
    const map = [
      hex(['common_grass', 'common_grass', 'white_clover'], { buff_tailed_bumblebee: 3, blackbird: 0.4 }),
      hex(['hawthorn'], { blackbird: 2 }, 0.6),
    ]
    expect(surveySite(map, 'meadow')).toEqual({ hexes: 2, coveredHexes: 1, plantKinds: 3, pollinatorKinds: 1, birdKinds: 1, habitatShare: 0.5 })
    // Scrub is part of a young wood.
    expect(surveySite(map, 'woodland').habitatShare).toBe(0.5)
  })

  // Surveys enough to climb every stage the survey meets, one per survey.
  const climb = (progress: SiteProgress, at: SiteSurvey) => {
    for (let i = 0; i < STABLE; i++) progress = advance(progress, at, targets, false)
    return progress
  }

  it('reach stages in order and keep them', () => {
    const start = { stage: 0, heldSeasons: 0 }
    // Birds without pioneers do not skip a stage.
    expect(advance(start, survey({ birdKinds: 3 }), targets, false).stage).toBe(0)
    // One stage per survey, so each is told on its own.
    const pioneers = advance(start, survey({ coveredHexes: 2, pollinatorKinds: 1 }), targets, false)
    expect(STAGES[pioneers.stage].title).toBe('Pioneers')
    const pollinated = advance(pioneers, survey({ coveredHexes: 2, pollinatorKinds: 1 }), targets, false)
    expect(STAGES[pollinated.stage].title).toBe('Pollinators')
    expect(advance(pollinated, survey({}), targets, false).stage).toBe(pollinated.stage)
  })

  it('count as stable only after the whole community holds through consecutive season changes', () => {
    let progress = climb({ stage: 0, heldSeasons: 0 }, thriving)
    expect(progress.stage).toBe(STABLE - 1)
    for (let season = 1; season < STABLE_SEASONS; season++) progress = advance(progress, thriving, targets, true)
    expect(progress).toMatchObject({ stage: STABLE - 1, heldSeasons: STABLE_SEASONS - 1 })
    // Plants falling short start the count again; mid-season checks do not count.
    progress = advance(progress, survey({ ...thriving, plantKinds: 1 }), targets, true)
    expect(progress.heldSeasons).toBe(0)
    for (let season = 0; season < STABLE_SEASONS; season++) progress = advance(advance(progress, thriving, targets, false), thriving, targets, true)
    expect(progress.stage).toBe(STABLE)
  })

  it('lose stability after two season changes in a row that fall short, and name what fell short', () => {
    let progress = climb({ stage: 0, heldSeasons: 0 }, thriving)
    for (let season = 0; season < STABLE_SEASONS; season++) progress = advance(progress, thriving, targets, true)
    expect(progress).toMatchObject({ stage: STABLE, restored: true })
    const poor = survey({ ...thriving, plantKinds: 1 })
    // One poor season is weathered.
    progress = advance(advance(progress, poor, targets, true), thriving, targets, true)
    expect(progress.stage).toBe(STABLE)
    progress = advance(advance(progress, poor, targets, true), poor, targets, true)
    expect(progress).toMatchObject({ stage: STABLE - 1, heldSeasons: 0, restored: true })
    expect(shortfall(poor, targets, 'meadow')).toEqual(['kinds of plant'])
    // A meadow gone to scrub is a meadow lost.
    expect(shortfall(survey({ ...thriving, habitatShare: 0.4 }), targets, 'meadow')).toEqual(['meadow ground'])
  })

  it('count animals seen in the last year as living here, so winter does not reset stability', () => {
    let progress = climb({ stage: 0, heldSeasons: 0 }, thriving)
    const winter = survey({ ...thriving, pollinatorKinds: 0, birdKinds: 0 })
    progress = advance(progress, winter, targets, true)
    expect(progress.heldSeasons).toBe(1)
    // Gone for three seasons in a row, they no longer count.
    const held = [2, 3, 0]
    for (const expected of held) {
      progress = advance(progress, winter, targets, true)
      expect(progress.heldSeasons).toBe(expected)
    }
    expect(progress.stage).toBe(STABLE - 1)
  })

  it('shape the wetland as a basin whose floor gathers a pond from wet ground', () => {
    const hollow = siteById('wetland')!
    const height = elevationOf(hollow)!
    expect(height(0, 0)).toBeCloseTo(1)
    expect([height(2, 2), height(3, 3)]).toEqual([0, 0])
    expect(height(1, 2)).toBeGreaterThan(0)
    // The meadow's vale falls east to its brook, and the brook falls south to the corner where it pools.
    const vale = elevationOf(siteById('meadow')!)!
    expect(vale(0, 2)).toBeGreaterThan(vale(5, 2))
    expect(vale(5, 0)).toBeGreaterThan(vale(5, 5))
    const all = [0, 1, 2, 3, 4, 5].flatMap(x => [0, 1, 2, 3, 4, 5].map(y => vale(x, y)))
    expect(Math.min(...all)).toBe(vale(5, 5))

    const engine = new SimulationEngine({ worldWidth: 5, worldHeight: 5, chunkSize: 32, tickRate: 10, masterSeed: 3, maxActiveChunks: 25 })
    engine.applyScenarioConditions({ biomeStates: { moisture: 0.85 }, elevation: (x, y) => Math.hypot(x - 2, y - 2) / Math.hypot(2, 2) })
    for (let day = 0; day < 60; day++) engine.update()
    const floor = engine.readChunk(2, 2)!
    expect(floor.elevation).toBe(0)
    expect(floor.biomeState.standingWater).toBeGreaterThan(0)
    expect(engine.readChunk(0, 0)!.biomeState.moisture).toBeLessThan(floor.biomeState.moisture)
  })
})
