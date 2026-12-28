/**
 * A map tile drawn from what grows in the hex: its trees, bushes, flowers and grasses on the ground of its habitat.
 * Every plant keeps its place from day to day, so a hex fills up as it grows.
 */
import { CAUSES } from '@/game/causes'
import type { Habitat, HexDescription, HexPlant, PlantActivity } from '@/game/hexDescription'
import { speciesInfo, type SpeciesInfo } from '@/game/speciesInfo'
import { FRAME, GROUND, LEAD, blades, bush, flower, svg, tree } from './hexTiles'

type Spot = [x: number, y: number]
/** Where plants may stand. Both lists have a prime length, so any stride through them visits every spot once. */
const LOW_SPOTS: Spot[] = [
  [26, 32], [42, 30], [56, 33], [16, 42], [34, 43], [50, 41], [64, 43], [23, 53], [41, 54],
  [59, 53], [13, 63], [31, 64], [49, 63], [66, 64], [24, 74], [41, 76], [57, 74],
]
const WOODY_SPOTS: Spot[] = [[39, 44], [21, 51], [58, 53], [35, 63], [54, 73], [19, 70], [37, 81]]
/** Figures per tile, so that a rich hex stays readable, and plants each one stands for. */
const LOW = { spots: LOW_SPOTS, max: 15, each: 3 }
const WOODY = { spots: WOODY_SPOTS, max: 6, each: 2 }
/** With fewer plants than this the bare ground still shows. */
const SPARSE = 5
const COVERED = new Set<Habitat>(['meadow', 'scrub', 'woodland', 'dry_grassland'])

const PETALS: Record<string, string> = {
  white: '#f8f3e4', cream: '#f0dfae', yellow: '#efc63a', pink: '#e08fa6', purple: '#8f5fa8', violet: '#7259b0',
  lilac: '#bba2d8', blue: '#5f7fd0', red: '#b84a3c', green: '#b5c98a', gray: '#d6d2c2', brown: '#b08a56',
}
const BARK: Record<string, string> = { white: '#e6e0d0', gray: '#8f8a80' }
const RESTING = '#93855c'
const AILING = '#cdb13c'

/** Stable 32-bit hash, so what is drawn in a hex keeps its place between renders. */
export function hash(text: string): number {
  let h = 2166136261
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619)
  return h >>> 0
}

/** Struggling, as the hex card says. A plant that only waits for a pollinator is in good health. */
const ails = (plant: HexPlant) => !!plant.limit && plant.limit !== CAUSES.no_pollinator.state

const stem = (x: number, y: number, h: number, color = '#4c6a3a') => `<path d="M${x} ${y} q-1 ${-h / 2} 0 ${-h}" fill="none" stroke="${color}" stroke-width="0.9" stroke-linecap="round"/>`
const dots = (spots: Spot[], r: number, fill: string, cls = '') =>
  spots.map(([x, y]) => `<circle cx="${x}" cy="${y}" r="${r}"${cls} fill="${fill}" stroke="${LEAD}" stroke-width="0.3"/>`).join('')

function herb(x: number, y: number, activity: PlantActivity, color: string, ailing: boolean): string {
  const stalk = stem(x, y, 8, ailing ? AILING : undefined)
  if (activity === 'flowering') return stalk + flower(x, y - 9, 2.4, PETALS[color] ?? PETALS.white, color === 'yellow' ? '#a8742a' : undefined)
  if (activity === 'fruiting') return stalk + dots([[x, y - 9]], 1.7, '#8a6a3c')
  const leaf = ailing ? AILING : activity === 'dormant' ? RESTING : '#5f8a3e'
  return `<g fill="${leaf}" stroke="#2f4424" stroke-width="0.3"><ellipse cx="${x - 2.4}" cy="${y - 2}" rx="2.8" ry="1.3" transform="rotate(35 ${x - 2.4} ${y - 2})"/><ellipse cx="${x + 2.4}" cy="${y - 2}" rx="2.8" ry="1.3" transform="rotate(-35 ${x + 2.4} ${y - 2})"/><ellipse cx="${x}" cy="${y - 3.4}" rx="1.2" ry="2.8"/></g>`
}

function grass(x: number, y: number, activity: PlantActivity, ailing: boolean): string {
  const ears = activity === 'flowering' || activity === 'fruiting' ? dots([[x + 1.8, y - 12], [x + 3, y - 9]], 1, '#cdb377') : ''
  return blades(ailing ? AILING : activity === 'dormant' ? RESTING : '#3f5a2e', [[x, y, 12], [x + 3, y + 1, 8]]) + ears
}

const fern = (x: number, y: number, activity: PlantActivity, ailing: boolean) =>
  `<g fill="none" stroke="${ailing ? AILING : activity === 'dormant' ? '#9a6b3a' : '#3f6b34'}" stroke-width="1.1" stroke-linecap="round"><path d="M${x} ${y} q-2 -8 -8 -9 M${x} ${y} q2 -8 8 -9 M${x} ${y} v-11"/><path d="M${x - 5} ${y - 9} l-1 3 M${x - 2.5} ${y - 6.5} l-2.5 2 M${x + 5} ${y - 9} l1 3 M${x + 2.5} ${y - 6.5} l2.5 2 M${x} ${y - 8} l-2 -2 M${x} ${y - 8} l2 -2" stroke-width="0.8"/></g>`

const moss = (x: number, y: number, ailing: boolean) => `<path d="M${x - 6} ${y} q6 -6 12 0Z" fill="${ailing ? AILING : '#7d9a45'}" stroke="#4c6a3a" stroke-width="0.5"/>`

function shrub(x: number, y: number, activity: PlantActivity, color: string, ailing: boolean): string {
  const spots: Spot[] = [[x - 5, y - 5], [x + 5, y - 6], [x, y - 10], [x - 1, y - 4], [x + 2, y - 1]]
  return bush(x, y - 4, ailing ? AILING : activity === 'dormant' ? '#7f7a52' : undefined)
    + (activity === 'flowering' ? dots(spots, 1.4, PETALS[color] ?? PETALS.white, ' class="petal"') : activity === 'fruiting' ? dots(spots, 1.2, '#a8332c') : '')
}

function draw(plant: HexPlant, kind: string, color: string, x: number, y: number): string {
  const ailing = ails(plant)
  // Struggling shows in the shape too, for eyes that do not tell yellow from green: soft plants fall over, and trees
  // and bushes lean and shed leaves.
  const droop = (body: string, angle = 38) => (ailing ? `<g class="droop" transform="rotate(${angle} ${x} ${y})">${body}</g>` : body)
  const shed = (body: string) => droop(body, 14) + (ailing ? dots([[x - 6, y - 2], [x + 8, y - 1], [x + 3, y + 2]], 1.1, AILING) : '')
  switch (kind) {
    case 'tree': return shed(tree(x, y, 0.9, ailing ? AILING : plant.activity === 'dormant' ? '#a39a68' : undefined, BARK[color]))
    case 'shrub': return shed(shrub(x, y, plant.activity, color, ailing))
    case 'grass': return droop(grass(x, y, plant.activity, ailing))
    case 'fern': return droop(fern(x, y, plant.activity, ailing))
    case 'moss': return moss(x, y, ailing)
    default: return droop(herb(x, y, plant.activity, color, ailing))
  }
}

interface Figure { plant: HexPlant; info: SpeciesInfo; round: number; x: number; y: number }

/** Who stands where in one layer: a figure of every kind first, then more of each where a spot is still free. */
function place(hexId: string, kinds: Array<{ plant: HexPlant; info: SpeciesInfo }>, { spots, max, each }: typeof LOW): Figure[] {
  const taken = new Set<number>()
  const figures: Figure[] = []
  const flowers = (figure: { plant: HexPlant }) => Number(figure.plant.activity === 'flowering')
  const seats = kinds
    .map(({ plant, info }) => ({ plant, info, h: hash(`${hexId}:${plant.id}`) }))
    // In an order of their own, not by number or stage, so that growing and flowering move nobody.
    .sort((a, b) => a.h - b.h)
    .map(seat => ({ ...seat, stride: 1 + ((seat.h >>> 8) % (spots.length - 1)) }))
  const add = ({ plant, info, h }: (typeof seats)[number], round: number, spot: number) => {
    taken.add(spot)
    // A little off the spot, each kind its own way, so that rows do not show.
    figures.push({ plant, info, round, x: spots[spot][0] + ((h >>> 16) % 5) - 2, y: spots[spot][1] + ((h >>> 20) % 5) - 2 })
  }
  for (const seat of seats) {
    let step = 0
    const spotAt = (n: number) => (seat.h + n * seat.stride) % spots.length
    while (taken.has(spotAt(step)) && step < spots.length) step++
    add(seat, 0, spotAt(step))
  }
  const more = seats.flatMap(seat => Array.from({ length: Math.min(spots.length, Math.ceil(seat.plant.count / each)) - 1 }, (_, i) => ({ seat, round: i + 1 })))
  more.sort((a, b) => a.round - b.round || flowers(b.seat) - flowers(a.seat) || b.seat.plant.count - a.seat.plant.count)
  for (const { seat, round } of more) {
    const spot = (seat.h + round * seat.stride) % spots.length
    if (!taken.has(spot)) add(seat, round, spot)
  }
  // Flowers come first: they are never left out of a crowded hex.
  return figures.sort((a, b) => a.round - b.round || flowers(b) - flowers(a)).slice(0, Math.max(max, figures.filter(figure => !figure.round && flowers(figure)).length))
}

/** The tile of a hex, as an image address. The same hex with the same plants always gets the same one. */
export function plantedTile(hexId: string, { habitat, plants }: HexDescription): string {
  const kinds = plants.map(plant => ({ plant, info: speciesInfo(plant.id) }))
  const woody = ({ info }: { info: SpeciesInfo }) => info.kind === 'tree' || info.kind === 'shrub'
  const body = [...place(hexId, kinds.filter(woody), WOODY), ...place(hexId, kinds.filter(kind => !woody(kind)), LOW)]
    .sort((a, b) => a.y - b.y)
    .map(({ plant, info, x, y }) => `<g data-plant="${plant.id}:${plant.activity}${ails(plant) ? ':struggling' : ''}">${draw(plant, info.kind, info.color ?? '', x, y)}</g><!--end-->`)
    .join('')
  const total = plants.reduce((sum, plant) => sum + plant.count, 0)
  return svg('0 0 78 92', GROUND[total < SPARSE && COVERED.has(habitat) ? 'bare' : habitat] + body + FRAME)
}
