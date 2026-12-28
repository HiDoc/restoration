import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import catalogue from '@/database/catalogue.json'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry'
import { PhenologyStage } from '@/simulation/WorldChunk'
import { useInterventionStore } from '@/stores/interventionStore'
import { plantStartingMeadow } from '@/game/startingMeadow'
import { habitatFit, rewardSpecies, STARTER_SEEDS, type HexConditions } from '@/game/seeds'
import type { SpeciesDefinition } from '@/simulation/SpeciesRegistry'
import { stageNeed, STAGES } from '@/game/sites'
import { isRipe } from '@/game/traits'

function world() {
  const engine = new SimulationEngine({
    worldWidth: 3, worldHeight: 3, chunkSize: 32, tickRate: 10, masterSeed: 42, maxActiveChunks: 9,
    seasonLengthTicks: 90, timePerTickMinutes: 1440,
  })
  engine.activateAllChunks()
  return engine
}

const at = (x: number, y: number) => ({ chunkId: `chunk_${x}_${y}`, x: 0.5, y: 0.5 })


/** Ids of the plants in a hex with seed at least this ripe. */
function ripeIn(engine: SimulationEngine, chunkId: string, least?: number): string[] {
  const ids: string[] = []
  engine.readChunks().get(chunkId)?.species.forEach((plant: any) => { if (isRipe(plant, least)) ids.push(plant.id) })
  return ids
}
describe('seed economy', () => {
  let store: ReturnType<typeof useInterventionStore>
  let engine: SimulationEngine

  beforeEach(() => {
    setActivePinia(createPinia())
    store = useInterventionStore()
    engine = world()
    store.initialize(engine)
  })

  it('starts with an empty pouch and fills it with the starter packet', () => {
    expect(store.seeds).toEqual({})
    store.addSeeds(STARTER_SEEDS)
    expect(store.seeds).toEqual(STARTER_SEEDS)
    expect(Object.keys(STARTER_SEEDS)).toContain(store.selectedPlantSpecies)
  })

  it('spends a seed to plant, and without one says why not', () => {
    store.addSeeds({ white_clover: 1 })
    store.selectIntervention('plant')
    const sow = () => store.executeIntervention({ ...at(1, 1), type: 'plant', data: { speciesId: 'white_clover' } })
    expect(sow()).toBe(true)
    expect(store.actionMessage).toBe('Planted White Clover.')
    expect(store.seeds).toEqual({})
    expect(store.selectedIntervention).toBeNull()
    expect(sow()).toBe(false)
    expect(store.actionMessage).toBe('You have no seeds of that species.')
  })

  it('says which plant made way when sowing clears a patch in a full hex', () => {
    const hex = engine.getChunk(1, 1)!
    for (let n = 0; hex.species.size < 64; n++) {
      hex.addSpecies({
        id: `grass_${n}`, speciesId: 'common_grass', x: 0.5, y: 0.5, biomass: 0.1, age: 0, health: 1,
        phenologyStage: PhenologyStage.VEGETATIVE, reproductiveOutput: 0, reproductiveUrge: 0, lastReproductionAttempt: 0,
      })
    }
    store.addSeeds({ primrose: 1 })
    expect(store.executeIntervention({ ...at(1, 1), type: 'plant', data: { speciesId: 'primrose' } })).toBe(true)
    expect(store.actionMessage).toBe('Cleared a small patch of Red Fescue and planted Primrose.')
    expect(engine.readChunk(1, 1)!.species.size).toBe(64)
  })

  it('collects a few seeds from ripe plants, which can then be sown', () => {
    plantStartingMeadow(engine)
    const collect = (x: number, y: number) => store.executeIntervention({ ...at(x, y), type: 'collect', data: { instanceIds: ripeIn(engine, `chunk_${x}_${y}`) } })
    expect(collect(1, 1)).toBe(false)
    expect(store.actionMessage).toBe('Nothing ripe to collect here yet.')

    let collected = false
    for (let day = 0; day < 360 && !collected; day += 10) {
      for (let tick = 0; tick < 10; tick++) engine.update()
      collected = [0, 1, 2].some(x => [0, 1, 2].some(y => collect(x, y)))
    }
    expect(collected).toBe(true)
    expect(store.actionMessage).toMatch(/^Collected \d .+ seed\.$/)
    const [species, count] = Object.entries(store.seeds)[0]
    expect(count).toBeGreaterThan(0)
    expect(count).toBeLessThanOrEqual(3)
    expect(store.executeIntervention({ ...at(0, 0), type: 'plant', data: { speciesId: species } })).toBe(true)
    expect(store.seeds[species] ?? 0).toBe(count - 1)
  })

  it('makes environmental interventions rest between uses, each on its own clock', () => {
    const use = (type: 'irrigate' | 'cleanse') => store.executeIntervention({ ...at(1, 1), type, data: {} })
    expect(use('irrigate')).toBe(true)
    expect(use('irrigate')).toBe(false)
    expect(store.actionMessage).toBe('Ready again in 5 days')
    expect(use('cleanse')).toBe(true)
    for (let tick = 0; tick < 5; tick++) engine.update()
    expect(use('irrigate')).toBe(true)
  })
})

describe('habitat fit', () => {
  const clover = SpeciesRegistry.getInstance().getSpecies('white_clover')!
  const hex = (biome: Partial<HexConditions["biomeState"]>, light = 0.9) => ({
    biomeState: { moisture: (clover.moistureRange.min + clover.moistureRange.max) / 2, canopy: 0, pollution: 0, soil: 0.6, ...biome },
    climateState: { light },
  })

  it('says a plant likes a hex that meets its needs', () => {
    expect(habitatFit(clover, hex({}))).toEqual({ good: true, words: 'Likes it here.' })
  })

  it('names every need a hex falls short of', () => {
    const shaded = hex({ moisture: clover.moistureRange.min - 0.1, canopy: 1 }, clover.lightRequirement)
    expect(habitatFit(clover, shaded).words).toBe('Too dry and too shady.')
    expect(habitatFit(clover, hex({ pollution: 0.5, soil: 0.1 })).words).toBe('Polluted and poor soil.')
    expect(habitatFit(clover, hex({ ph: clover.pHRange.max + 0.5 })).words).toBe('Soil too alkaline.')
    expect(habitatFit(clover, hex({ ph: clover.pHRange.min - 0.5 })).words).toBe('Soil too acid.')
  })

  it('counts poor soil as slow growth, not a misfit', () => {
    expect(habitatFit(clover, hex({ soil: 0.1 }))).toEqual({ good: true, words: 'Likes it here, though the soil is poor: it will grow slowly.' })
  })
})

describe('goal rewards', () => {
  const ground = { biomeState: { moisture: 0.25, canopy: 0, pollution: 0, soil: 0.6 }, climateState: { light: 0.9 } }
  const place = (...ids: string[]) => ({ ...ground, species: ids.map(speciesId => ({ speciesId })) })
  const plants = catalogue.plants as unknown as SpeciesDefinition[]

  it('send a plant neither on the map nor in the pouch, one of the site’s habitat that would like the ground here', () => {
    const def = (id: string | null) => plants.find(plant => plant.id === id)!
    const first = rewardSpecies([place(), place()], {}, 'meadow')
    expect(habitatFit(def(first), ground).good).toBe(true)
    expect(def(first).preferredBiomes).toContain('grassland')
    // Not one already growing, nor one in the pouch.
    const next = rewardSpecies([place(first!)], {}, 'meadow')
    expect(next).not.toBe(first)
    expect(rewardSpecies([place()], { [first!]: 3 }, 'meadow')).not.toBe(first)
    // A meadow keeps its hedges: shrubs belong, trees of the wood do not.
    expect(def('hazel').category).toBe('shrub')
    const meadowPlants = plants.filter(plant => plant.preferredBiomes.includes('grassland' as any) || plant.category === 'shrub').map(plant => plant.id)
    expect(rewardSpecies([place(...meadowPlants)], {}, 'meadow')).toBeNull()
    expect(rewardSpecies([place(...meadowPlants.filter(id => id !== 'hazel'))], {}, 'meadow')).toBe(habitatFit(def('hazel'), ground).good ? 'hazel' : null)
  })

  it('send first what suits most of the site, not one odd hex', () => {
    const chalk = (moisture: number, ph: number) => ({ ...place(), biomeState: { ...ground.biomeState, moisture, ph } })
    // Five dry hexes of chalk and one wet, less alkaline hollow.
    const site = [...Array.from({ length: 5 }, () => chalk(0.3, 7.8)), chalk(0.9, 7.4)]
    const reward = plants.find(plant => plant.id === rewardSpecies(site, {}, 'dry_grassland'))!
    expect(reward.pHRange.max).toBeGreaterThanOrEqual(7.8)
    expect(reward.moistureRange.min).toBeLessThanOrEqual(0.3)
  })

  it('favour what the next stage needs: flowers for pollinators, food for birds', () => {
    const def = (id: string | null) => plants.find(plant => plant.id === id)!
    expect(def(rewardSpecies([place()], {}, 'meadow', 'pollinators')).pollination).toBe('insect')
    const birdPlants = new Set(catalogue.interactions.filter(link => link.species_b_type === 'bird').map(link => link.species_a_id))
    expect(birdPlants.has(rewardSpecies([place()], {}, 'meadow', 'birds')!)).toBe(true)
    expect(stageNeed(STAGES.findIndex(stage => stage.title === 'Pioneers'))).toBe('pollinators')
    expect(stageNeed(STAGES.length - 1)).toBeUndefined()
  })
})
