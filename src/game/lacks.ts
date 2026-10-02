/**
 * What the land lacks, read from the map the way a warden would walk it: each gap names what is missing and what
 * the player can do about it. Nothing is written per site; the gaps follow from what grows where.
 */
import catalogue from '@/database/catalogue.json'
import { list } from './hexDescription'
import { BIRD_PLANTS, type StageNeed } from './seeds'
import { neighbours } from './watching'

export interface Lack { id: 'reach' | 'struggle' | 'flowers' | 'fruit'; text: string }

interface MappedHex {
  x: number
  y: number
  species: { forEach(fn: (plant: { speciesId: string; limit?: string }) => void): void }
}

const ECOLOGY = new Map(catalogue.plants.map(plant => [plant.id, plant]))
// Only seasons something in the catalogue flowers in for insects: a gap the player cannot close is not a gap.
const SEASONS = ['spring', 'summer', 'autumn'].filter(season =>
  catalogue.plants.some(plant => plant.pollination === 'insect' && plant.ecology.floweringSeasons.includes(season)))
// Struggle is named when it marks the site, not a hex or two of a large one.
const STRUGGLING_SHARE = 0.25
// The gap the next stage needs closed comes first; without one, ground before flowers before fruit.
const ORDER: Lack['id'][] = ['reach', 'struggle', 'flowers', 'fruit']
const FIRST: Record<StageNeed, Lack['id']> = { pollinators: 'flowers', birds: 'fruit' }

/** The biggest gaps on the site, most pressing first. */
export function lacks(hexes: Iterable<MappedHex>, need?: StageNeed, shown = 2): Lack[] {
  const map = [...hexes]
  const growing = new Set<string>()
  const planted = new Set<string>()
  let struggling = 0
  for (const hex of map) {
    let plants = 0
    let limited = 0
    hex.species.forEach(plant => {
      growing.add(plant.speciesId)
      plants += 1
      if (plant.limit) limited += 1
    })
    if (plants) planted.add(`${hex.x},${hex.y}`)
    if (plants && limited * 2 >= plants) struggling += 1
  }
  const found: Lack[] = []

  // Bare ground with no plants beside it: seed that falls or blows rarely carries that far.
  const unreached = map.filter(hex => !planted.has(`${hex.x},${hex.y}`) && !neighbours(hex.x, hex.y).some(([x, y]) => planted.has(`${x},${y}`))).length
  if (unreached) found.push({ id: 'reach', text: `${unreached} bare ${unreached === 1 ? 'hex lies' : 'hexes lie'} beyond the reach of seed: sow there.` })

  if (struggling && struggling >= STRUGGLING_SHARE * planted.size) found.push({ id: 'struggle', text: `Plants struggle in ${struggling} ${struggling === 1 ? 'hex' : 'hexes'}: the hex card says why; sow what suits the ground there.` })

  const flowering = new Set<string>()
  for (const id of growing) {
    const plant = ECOLOGY.get(id)
    if (plant?.pollination === 'insect') plant.ecology.floweringSeasons.forEach(season => flowering.add(season))
  }
  const bare = SEASONS.filter(season => !flowering.has(season))
  if (growing.size && bare.length) found.push({ id: 'flowers', text: `Nothing here flowers for insects in ${list(bare)}: sow a plant that does.` })

  if (growing.size && ![...growing].some(id => BIRD_PLANTS.has(id))) found.push({ id: 'fruit', text: 'No fruit or seed here that birds eat: sow a shrub or herb they feed on.' })

  const rank = (id: Lack['id']) => (need && FIRST[need] === id ? -1 : ORDER.indexOf(id))
  return found.sort((a, b) => rank(a.id) - rank(b.id)).slice(0, shown)
}
