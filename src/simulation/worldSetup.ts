/**
 * Founding a site: each hex's starting ground and climate, the opening grass, seed and established plants in the
 * centre, and the site's own conditions. Each draws on a named random stream, asked for at the same moment every
 * time, so a site is founded the same way each time.
 */
import type { SeededRNG } from './SeededRNG'
import { PhenologyStage, type SpeciesInstance, type WorldChunk } from './WorldChunk'
import { SpeciesRegistry } from './SpeciesRegistry'

export type RngFor = (domain: string) => SeededRNG

/** What a site sets on its ground before play. */
export interface ScenarioConditions {
  biomeStates?: {
    temperature?: number
    moisture?: number
    light?: number
    nutrients?: number
    pollution?: number
    /** How freely water sinks through the ground, 0 (clay) to 1 (chalk). */
    permeability?: number
  }
  clearSpecies?: boolean
  initialSpecies?: string[]
  /** Species that start as adult plants in the centre, as if the meadow had grown for years. */
  establishedSpecies?: string[]
  /** The lie of the land: each hex's height, 0 (hollow) to 1 (rise). */
  elevation?: (x: number, y: number) => number
  /** Each hex's soil pH. */
  ph?: (x: number, y: number) => number
}

/** The hexes within `radius` of the map's centre. */
export function centreChunks(chunkAt: (x: number, y: number) => WorldChunk | null, width: number, height: number, radius: number): WorldChunk[] {
  const [cx, cy] = [Math.floor(width / 2), Math.floor(height / 2)]
  const chunks: WorldChunk[] = []
  for (let x = cx - radius; x <= cx + radius; x++) {
    for (let y = cy - radius; y <= cy + radius; y++) {
      if (x < 0 || x >= width || y < 0 || y >= height) continue
      const chunk = chunkAt(x, y)
      if (chunk) chunks.push(chunk)
    }
  }
  return chunks
}

/** A hex's starting ground, varied a little, and its climate: cooler towards the edges, less light to the north
 * and south. */
export function varyGround(chunk: WorldChunk, rng: SeededRNG, width: number, height: number): void {
  chunk.biomeState = {
    vitality: rng.nextFloat(0.3, 0.7),
    soil: rng.nextFloat(0.4, 0.8),
    moisture: rng.nextFloat(0.2, 0.6),
    diversity: rng.nextFloat(0.1, 0.4),
    canopy: rng.nextFloat(0.0, 0.3),
    pollution: rng.nextFloat(0.0, 0.2),
    invasion: rng.nextFloat(0.0, 0.3),
    succession: rng.nextFloat(0.1, 0.4),
  }
  const [centerX, centerY] = [width / 2, height / 2]
  const distanceFromCenter = Math.sqrt(Math.pow(chunk.x - centerX, 2) + Math.pow(chunk.y - centerY, 2))
  const maxDistance = Math.sqrt(centerX * centerX + centerY * centerY)
  chunk.climateState.temperature = 25 - (distanceFromCenter / maxDistance) * 15 + rng.nextGaussian(0, 3)
  const latitudeFactor = Math.abs(chunk.y - centerY) / centerY
  chunk.climateState.light = Math.max(0.2, 1.0 - latitudeFactor * 0.3)
}

/** Exactly three Common Grass plants in each centre hex, and none elsewhere, so the site opens on a clean patch. */
export function grassBaseline(chunks: Map<string, WorldChunk>, centre: WorldChunk[], rngFor: RngFor): void {
  const grass = SpeciesRegistry.getInstance().getSpecies('common_grass')
  if (!grass) return
  const rng = rngFor('baseline_grass')
  const inCentre = new Set(centre.map(chunk => chunk.id))
  chunks.forEach(chunk => {
    if (!inCentre.has(chunk.id)) {
      const idsToRemove: string[] = []
      chunk.species.forEach((inst, id) => { if (inst.speciesId === 'common_grass') idsToRemove.push(id) })
      idsToRemove.forEach(id => chunk.species.delete(id))
      return
    }
    const existing = Array.from(chunk.species.values()).filter(inst => inst.speciesId === 'common_grass')
    if (existing.length > 3) {
      existing.sort((a, b) => a.biomass - b.biomass).slice(0, existing.length - 3).forEach(inst => chunk.species.delete(inst.id))
    }
    for (let i = existing.length; i < 3; i++) {
      const inst: SpeciesInstance = {
        id: `grass_${chunk.x}_${chunk.y}_${i}`,
        speciesId: 'common_grass',
        x: rng.nextFloat(0.3, 0.7),
        y: rng.nextFloat(0.3, 0.7),
        biomass: Math.max(0.05, grass.maxBiomass * rng.nextFloat(0.08, 0.15)),
        // The world opens on an existing meadow, so its grass is already old enough to flower.
        age: (grass.maturityDays ?? 0) + Math.floor(rng.nextFloat(0, grass.lifespanTicks * 0.05)),
        phenologyStage: PhenologyStage.VEGETATIVE,
        health: rng.nextFloat(0.75, 0.95),
        reproductiveOutput: 0,
        reproductiveUrge: 0,
        lastReproductionAttempt: 0,
      }
      chunk.addSpecies(inst)
    }
  })
}

/** Adult plants of a species in the centre hexes: past maturity and above the flowering biomass. */
export function establishPlants(centre: WorldChunk[], speciesId: string, perChunk: number, rngFor: RngFor): void {
  const def = SpeciesRegistry.getInstance().getSpecies(speciesId)
  if (!def) return
  const rng = rngFor('established_plants')
  for (const chunk of centre) {
    for (let i = 0; i < perChunk; i++) {
      chunk.addSpecies({
        id: `${speciesId}_established_${chunk.x}_${chunk.y}_${i}`,
        speciesId,
        x: rng.nextFloat(0.2, 0.8),
        y: rng.nextFloat(0.2, 0.8),
        biomass: Math.min(def.maxBiomass, def.reproductionThreshold * rng.nextFloat(1.2, 2)),
        age: (def.maturityDays ?? 0) + rng.nextInt(0, 60),
        phenologyStage: PhenologyStage.VEGETATIVE,
        health: rng.nextFloat(0.8, 0.95),
        reproductiveOutput: 0,
        reproductiveUrge: 0,
        lastReproductionAttempt: 0,
      })
    }
  }
}

export interface SeedOptions { clearExistingSpeciesSeeds?: boolean; seedsPerChunk?: number; maturityTicks?: number; viability?: number }

/** Seed of a species sown in the centre hexes. */
export function seedArea(centre: WorldChunk[], speciesId: string, opts: SeedOptions, rngFor: RngFor): void {
  const seedsPerChunk = Math.max(1, opts.seedsPerChunk ?? 3)
  const maturity = Math.max(1, Math.floor(opts.maturityTicks ?? 2))
  const viability = Math.min(1, Math.max(0.1, opts.viability ?? 0.9))
  const rng = rngFor('center_seeding')
  centre.forEach(chunk => {
    if (opts.clearExistingSpeciesSeeds) {
      const bank = (chunk as any).seedBank || []
      ;(chunk as any).seedBank = bank.filter((s: any) => s.speciesId !== speciesId)
    }
    for (let i = 0; i < seedsPerChunk; i++) {
      chunk.addSeed({ speciesId, x: rng.nextFloat(0.2, 0.8), y: rng.nextFloat(0.2, 0.8), viability, maturityTicks: maturity })
    }
  })
}

/** The site's ground: its lie, soil pH and starting conditions on every hex, cleared of plants if asked. */
export function applyGround(chunks: Map<string, WorldChunk>, conditions: ScenarioConditions): void {
  const { biomeStates, clearSpecies, elevation, ph } = conditions
  if (elevation) chunks.forEach(chunk => { chunk.elevation = elevation(chunk.x, chunk.y) })
  if (ph) chunks.forEach(chunk => { chunk.biomeState.ph = ph(chunk.x, chunk.y) })
  if (biomeStates) {
    chunks.forEach(chunk => {
      if (biomeStates.temperature !== undefined) chunk.climateState.temperature = biomeStates.temperature
      if (biomeStates.moisture !== undefined) chunk.biomeState.moisture = biomeStates.moisture
      if (biomeStates.light !== undefined) chunk.climateState.light = biomeStates.light
      if (biomeStates.nutrients !== undefined) chunk.biomeState.soil = biomeStates.nutrients
      if (biomeStates.pollution !== undefined) chunk.biomeState.pollution = biomeStates.pollution
      if (biomeStates.permeability !== undefined) chunk.biomeState.permeability = biomeStates.permeability
    })
  }
  if (clearSpecies) {
    chunks.forEach(chunk => {
      chunk.species.clear()
      chunk.seedBank = []
    })
  }
}
