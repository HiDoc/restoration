import catalogue from '@/database/catalogue.json'
import type { SpeciesDefinition } from '@/simulation/SpeciesRegistry'
import { list, type Habitat } from './hexDescription'

/** A new game's pouch: two plants the starting meadow lacks, each feeding animals the meadow cannot. */
export const STARTER_SEEDS: Record<string, number> = { pioneer_willow: 3, silver_birch: 3 }

/** Seeds sent for each completed goal. */
export const REWARD_SEEDS = 3

interface Place { species: { forEach(fn: (plant: { speciesId: string }) => void): void } }

/** What a site's next stage needs its plants to offer. */
export type StageNeed = 'pollinators' | 'birds'

// Plants some bird feeds on or nests in, from the catalogue's links.
export const BIRD_PLANTS = new Set(catalogue.interactions.filter(link => link.species_b_type === 'bird').map(link => link.species_a_id))
const OFFERS: Record<StageNeed, (plant: SpeciesDefinition) => boolean> = {
  pollinators: plant => plant.pollination === 'insect',
  birds: plant => BIRD_PLANTS.has(plant.id),
}

// The catalogue's biomes for each site's habitat: a reward must be a plant of that kind of place. A wet hollow
// holds wet grassland around its fen and carr; the ground decides which of those suit which hex.
const BIOMES: Partial<Record<Habitat, string[]>> = {
  meadow: ['grassland'], dry_grassland: ['grassland'], woodland: ['temperate_forest'], wetland: ['wetland', 'grassland'],
}
// Grassland keeps its hedges and scrub: shrubs belong there, where trees of the wood do not.
const HEDGED: Habitat[] = ['meadow', 'dry_grassland']

/**
 * A catalogue plant neither growing on the map nor in the pouch, so each reward brings a new species in: of those
 * native to the site's habitat that would like some hex here, the one suited to the most hexes that offers what
 * the next stage needs, then the one suited to the most hexes. None when nothing belongs: a pine sent to a meadow
 * is no reward.
 */
export function rewardSpecies(chunks: Iterable<Place & HexConditions>, pouch: Record<string, number>, habitat: Habitat, need?: StageNeed): string | null {
  const hexes = [...chunks]
  const have = new Set(Object.keys(pouch))
  for (const chunk of hexes) chunk.species.forEach(plant => have.add(plant.speciesId))
  const biomes = BIOMES[habitat]
  const belongs = (plant: SpeciesDefinition) =>
    !biomes || (plant.preferredBiomes as string[]).some(biome => biomes.includes(biome)) || (HEDGED.includes(habitat) && plant.category === 'shrub')
  const missing = (catalogue.plants as SpeciesDefinition[]).filter(plant => !have.has(plant.id) && belongs(plant))
  const fits = new Map(missing.map(plant => [plant, hexes.filter(hex => habitatFit(plant, hex).good).length]))
  const suited = missing.filter(plant => fits.get(plant)! > 0).sort((a, b) => fits.get(b)! - fits.get(a)!)
  return ((need && suited.find(OFFERS[need])) ?? suited[0])?.id ?? null
}

export interface HexConditions {
  biomeState: { moisture: number; canopy: number; pollution: number; soil: number; ph?: number }
  climateState: { light: number }
}

export interface HabitatFit { good: boolean; words: string }

// Pollution above this is worth a warning. Poor soil slows every plant alike, so it is a caveat, not a misfit.
const POLLUTED = 0.3
const POOR_SOIL = 0.3

/**
 * How a species would fare in a hex, in words, from the stress terms the engine applies to a growing plant.
 * Temperature is left out: it follows the season across the whole map, not the hex.
 */
export function habitatFit(species: SpeciesDefinition, hex: HexConditions): HabitatFit {
  const { moisture, canopy, pollution, soil, ph } = hex.biomeState
  const groundLight = hex.climateState.light * (1 - canopy * (1 - species.shadeToleranceMax))
  const problems = [
    moisture < species.moistureRange.min && 'too dry',
    moisture > species.moistureRange.max && 'too wet',
    groundLight < species.lightRequirement && 'too shady',
    pollution > POLLUTED && 'polluted',
    ph !== undefined && ph < species.pHRange.min && 'soil too acid',
    ph !== undefined && ph > species.pHRange.max && 'soil too alkaline',
  ].filter((problem): problem is string => Boolean(problem))
  const poor = soil < POOR_SOIL
  if (problems.length === 0) return { good: true, words: poor ? 'Likes it here, though the soil is poor: it will grow slowly.' : 'Likes it here.' }
  const text = list(poor ? [...problems, 'poor soil'] : problems)
  return { good: false, words: `${text[0].toUpperCase()}${text.slice(1)}.` }
}

export interface PouchOption { key: string; speciesId: string; origin?: string; label: string }

/**
 * The pouch as the planting list shows it: one line per species, split by the site the seed was set on once a
 * species holds seed from more than one, so the player can choose which to sow.
 */
export function pouchOptions(pouch: Record<string, Record<string, number>>, nameOf: (id: string) => string, siteName: (id: string) => string): PouchOption[] {
  return Object.entries(pouch).flatMap(([speciesId, origins]) => {
    const name = nameOf(speciesId)
    const groups = Object.entries(origins)
    if (groups.length === 1) return [{ key: speciesId, speciesId, label: `${name} × ${groups[0][1]}` }]
    return groups.map(([origin, count]) => ({
      key: `${speciesId}|${origin}`,
      speciesId,
      origin,
      label: `${name}, ${origin ? `from ${siteName(origin)}` : 'packet seed'} × ${count}`,
    }))
  })
}
