/**
 * What success brings next: succession pressing on what the player restored. Each conflict names the hexes it
 * holds and the remedy a warden would use. Read from the map, like the land's gaps.
 */
import type { Habitat } from './hexDescription'
import { speciesInfo } from './speciesInfo'

export interface Conflict { id: 'scrub' | 'taking_over' | 'shade' | 'drowning'; hexes: string[]; text: string }

interface MappedHex {
  id: string
  species: { forEach(fn: (plant: { speciesId: string; limit?: string }) => void): void }
}

const GRASSLAND: Habitat[] = ['meadow', 'dry_grassland']
const WOODY = new Set(['tree', 'shrub'])
const SWARD = new Set(['grass', 'herb'])
// A third of a meadow hex in trees and shrubs is scrub on its way to wood.
const SCRUB_SHARE = 1 / 3
// One species holding three quarters of a hex of some size has crowded the rest out.
const TAKEN = 0.75
const TAKEN_MIN_PLANTS = 8
const HELD_BACK = 0.5

const hexWord = (n: number) => (n === 1 ? '1 hex' : `${n} hexes`)

/** The conflicts on the site, those holding the most hexes first. */
export function conflicts(hexes: Iterable<MappedHex>, habitat: Habitat): Conflict[] {
  const grassland = GRASSLAND.includes(habitat)
  const found = { scrub: [] as string[], taking_over: [] as string[], shade: [] as string[], drowning: [] as string[] }
  const takers = new Map<string, number>()
  for (const hex of hexes) {
    let plants = 0
    let woody = 0
    let sward = 0
    let shaded = 0
    let waterlogged = 0
    const counts = new Map<string, number>()
    hex.species.forEach(plant => {
      const kind = speciesInfo(plant.speciesId).kind
      plants += 1
      counts.set(plant.speciesId, (counts.get(plant.speciesId) ?? 0) + 1)
      if (WOODY.has(kind)) woody += 1
      if (SWARD.has(kind)) {
        sward += 1
        if (plant.limit === 'shade') shaded += 1
      }
      if (plant.limit === 'waterlogging') waterlogged += 1
    })
    if (!plants) continue
    if (grassland && woody >= SCRUB_SHARE * plants) found.scrub.push(hex.id)
    const [top, most] = [...counts].sort((a, b) => b[1] - a[1])[0]
    if (plants >= TAKEN_MIN_PLANTS && most >= TAKEN * plants) {
      found.taking_over.push(hex.id)
      takers.set(top, (takers.get(top) ?? 0) + 1)
    }
    if (sward && shaded >= HELD_BACK * sward) found.shade.push(hex.id)
    if (waterlogged >= HELD_BACK * plants) found.drowning.push(hex.id)
  }
  const taker = [...takers].sort((a, b) => b[1] - a[1])[0]?.[0]
  const text: Record<Conflict['id'], (n: number) => string> = {
    scrub: n => `Scrub is closing over ${hexWord(n)}: cut hay while the trees and shrubs are seedlings, coppice them once grown.`,
    taking_over: n => `${taker ? speciesInfo(taker).name : 'One plant'} is taking over ${hexWord(n)}: ${grassland ? 'cut hay to give the others room' : 'coppice to let light in for the others'}.`,
    shade: n => `Shade is holding back the flowers in ${hexWord(n)}: coppice to let light reach the ground.`,
    drowning: n => `Plants are drowning in ${hexWord(n)}: sow what stands water there, such as yellow flag or marsh marigold.`,
  }
  return (Object.keys(found) as Conflict['id'][])
    .filter(id => found[id].length)
    .map(id => ({ id, hexes: found[id], text: text[id](found[id].length) }))
    .sort((a, b) => b.hexes.length - a.hexes.length)
}

/** Why a stable site slipped back: a hazard of the past year if there was one, else the worst conflict. */
export function lossCause(hazards: { droughtYear: boolean; damFailed: boolean }, found: Conflict[]): string {
  if (hazards.droughtYear) return 'The drought year took its toll. Sow what stands a dry summer, and the rest returns with the rain.'
  if (hazards.damFailed) return 'Since the beaver’s dam failed, the ground it held wet is drying: sow plants of drier ground there.'
  return found[0]?.text ?? 'The Codex shows which plants and animals are missing; sow for them.'
}
