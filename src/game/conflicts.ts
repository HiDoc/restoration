/**
 * What success brings next: succession pressing on what the player restored. Each conflict names the hexes it
 * holds and the remedy a warden would use. Read from the map, like the land's gaps.
 */
import type { Habitat } from './hexDescription'
import { speciesInfo } from './speciesInfo'

export interface Conflict { id: 'scrub' | 'taking_over' | 'shade' | 'drowning'; hexes: string[]; text: string }

interface MappedHex {
  id: string
  biomeState?: { shrubCover?: number }
  species: { forEach(fn: (plant: { speciesId: string; biomass?: number; limit?: string }) => void): void }
}

const GRASSLAND: Habitat[] = ['meadow', 'dry_grassland']
const SWARD = new Set(['grass', 'herb'])
// Shrubs shading a third of a grassland hex's ground: scrub on its way to wood.
const SCRUB_COVER = 1 / 3
// One species holding three quarters of a hex's grasses and herbs, by weight, has crowded the rest out.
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
    let sward = 0
    let swardWeight = 0
    let shaded = 0
    let waterlogged = 0
    const weight = new Map<string, number>()
    hex.species.forEach(plant => {
      plants += 1
      if (SWARD.has(speciesInfo(plant.speciesId).kind)) {
        sward += 1
        swardWeight += plant.biomass ?? 1
        weight.set(plant.speciesId, (weight.get(plant.speciesId) ?? 0) + (plant.biomass ?? 1))
        if (plant.limit === 'shade') shaded += 1
      }
      if (plant.limit === 'waterlogging') waterlogged += 1
    })
    if (!plants) continue
    if (grassland && (hex.biomeState?.shrubCover ?? 0) >= SCRUB_COVER) found.scrub.push(hex.id)
    const [top, most] = [...weight].sort((a, b) => b[1] - a[1])[0] ?? ['', 0]
    if (sward >= TAKEN_MIN_PLANTS && most >= TAKEN * swardWeight) {
      found.taking_over.push(hex.id)
      takers.set(top, (takers.get(top) ?? 0) + 1)
    }
    if (sward && shaded >= HELD_BACK * sward) found.shade.push(hex.id)
    if (waterlogged >= HELD_BACK * plants) found.drowning.push(hex.id)
  }
  const taker = [...takers].sort((a, b) => b[1] - a[1])[0]?.[0]
  const text: Record<Conflict['id'], (n: number) => string> = {
    scrub: n => `Scrub is shading ${hexWord(n)}: coppice the shrubs, and cut hay to keep their seedlings down.`,
    taking_over: n => `${taker ? speciesInfo(taker).name : 'One plant'} is taking over ${hexWord(n)}: ${grassland ? 'cut hay, which takes the tallest plants down most' : 'sow other plants of the wood floor among it'}.`,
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
