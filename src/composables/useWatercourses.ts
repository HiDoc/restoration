/**
 * Water on the map: the marker a trace releases, the courses the player has charted (drawn each day, flowing or
 * dry), and the strandlines at their ends, where water leaves the seed it carried.
 */
import { computed, ref, watch, type Ref } from 'vue'
import catalogue from '@/database/catalogue.json'
import { bedFrom, traceWater, traceWords } from '@/game/fieldwork'

interface WaterHex {
  id: string
  x: number
  y: number
  bed?: string | null
  running?: boolean
  charted?: boolean
  drift?: number
  species: { forEach(fn: (plant: { speciesId: string }) => void): void }
}
type Place = { x: number; y: number }

/** Lands a stream flows into from beyond the site, bringing seed from upstream to the strandline. */
const FED_FROM_UPSTREAM = new Set(['brook', 'valley'])
const WATER_BORNE = catalogue.plants.filter(plant => plant.seedDispersal === 'water').map(plant => plant.id)

const place = ({ x, y }: Place): Place => ({ x, y })

export function useWatercourses(world: {
  hexes: () => WaterHex[]
  selected: Ref<Place | null>
  terrain: () => string | undefined
  pouch: () => Record<string, number>
  apply: (type: 'trace' | 'strandline', data?: Record<string, unknown>) => boolean
}) {
  const trace = ref<Place[]>([])
  watch(world.selected, () => { trace.value = [] })
  const traceText = computed(() => {
    const at = world.selected.value
    return trace.value.length && at && trace.value[0].x === at.x && trace.value[0].y === at.y ? traceWords(trace.value) : ''
  })

  /** Each charted course: its whole bed, and how many of its steps are flowing now. */
  const courses = computed(() => {
    const hexes = world.hexes()
    return hexes.filter(hex => hex.charted).map(hex => {
      const bed = bedFrom(hexes, hex.id)
      return { key: hex.id, path: bed.map(place), flowing: traceWater(hexes, hex.id).length - 1, end: bed[bed.length - 1] }
    })
  })
  const fedFromUpstream = computed(() => FED_FROM_UPSTREAM.has(world.terrain() ?? ''))
  /** Drifted seed waiting at the end of each charted course, by hex id. */
  const strandlines = computed(() => Object.fromEntries(courses.value.map(course => [course.end.id, course.end.drift ?? 0])))
  const strandlineHere = computed(() => {
    const at = world.selected.value
    const drift = at && strandlines.value[`chunk_${at.x}_${at.y}`]
    return drift !== undefined && drift !== null && (drift > 0 || fedFromUpstream.value)
  })

  function traceHere() {
    const at = world.selected.value
    if (at && world.apply('trace')) trace.value = traceWater(world.hexes(), `chunk_${at.x}_${at.y}`).map(place)
  }

  /** Search the strandline; where a stream flows in, a seed from upstream may lie there too. */
  function searchStrandline() {
    const here = new Set(Object.keys(world.pouch()))
    for (const hex of world.hexes()) hex.species.forEach(plant => here.add(plant.speciesId))
    const upstream = fedFromUpstream.value ? WATER_BORNE.filter(id => !here.has(id)) : []
    const beyond = upstream[Math.floor(Math.random() * upstream.length)]
    world.apply('strandline', beyond ? { beyond } : {})
  }

  return { trace, traceText, courses, strandlines, strandlineHere, traceHere, searchStrandline }
}
