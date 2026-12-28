import { describe, expect, it } from 'vitest'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { PhenologyStage } from '@/simulation/WorldChunk'
import { siteById } from '@/game/sites'

// A hay meadow is cut once a year: scrub is held back only if a year's growth still falls to that cut.
describe('shrubs in a hay meadow', () => {
  it.each(['hawthorn', 'hazel'])('a %s seedling is still taken by the hay cut after a year', speciesId => {
    const engine = new SimulationEngine({
      worldWidth: 1, worldHeight: 1, chunkSize: 16, tickRate: 10, masterSeed: 7,
      maxActiveChunks: 1, seasonLengthTicks: 90, timePerTickMinutes: 1440,
    })
    engine.applyScenarioConditions({ biomeStates: siteById('meadow')!.conditions })
    const hex = engine.getChunk(0, 0)!
    hex.addSpecies({
      id: 'seedling', speciesId, x: 0.5, y: 0.5, biomass: 0.08, age: 0, health: 1,
      phenologyStage: PhenologyStage.VEGETATIVE, reproductiveOutput: 0, reproductiveUrge: 0, lastReproductionAttempt: 0,
    })
    engine.advance(360)
    expect(engine.readChunk(0, 0)!.species.has('seedling')).toBe(true)

    expect(engine.executeIntervention({ type: 'hay_cut', chunkId: hex.id, x: 0.5, y: 0.5, data: {} })).toBe(true)
    expect(engine.readChunk(0, 0)!.species.has('seedling')).toBe(false)
  })
})
