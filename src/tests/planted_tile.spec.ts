import { describe, expect, it } from 'vitest'
import { plantedTile } from '@/components/simulation/plantedTile'
import { describeHex } from '@/game/hexDescription'
import catalogue from '@/database/catalogue.json'

type Patch = [speciesId: string, phenologyStage: string, count: number]
const hex = (patches: Patch[]) => describeHex({
  biomeState: { moisture: 0.6 },
  species: patches.flatMap(([speciesId, phenologyStage, count]) => Array.from({ length: count }, () => ({ speciesId, phenologyStage }))),
})
/** The drawn plants of a tile, as "species:activity" once per figure, with their markup. */
const figures = (patches: Patch[], id = 'chunk_1_1') =>
  [...decodeURIComponent(plantedTile(id, hex(patches))).matchAll(/<g data-plant="([^"]+)".*?<!--end-->/g)].map(match => ({ plant: match[1], markup: match[0] }))
const plants = (patches: Patch[]) => figures(patches).map(figure => figure.plant)

describe('plantedTile', () => {
  it('draws the plants that grow there', () => {
    expect(new Set(plants([['white_clover', 'flowering', 4], ['hawthorn', 'vegetative', 2]]))).toEqual(new Set(['white_clover:flowering', 'hawthorn:growing']))
    expect(plants([['pioneer_willow', 'vegetative', 1]])).toEqual(['pioneer_willow:growing'])
    expect(plants([])).toEqual([])
  })

  it('draws the same hex the same way, and different plants differently', () => {
    const meadow: Patch[] = [['wild_bluebell', 'flowering', 3], ['common_grass', 'vegetative', 6]]
    expect(plantedTile('chunk_1_1', hex(meadow))).toBe(plantedTile('chunk_1_1', hex(meadow)))
    expect(plantedTile('chunk_1_1', hex(meadow))).not.toBe(plantedTile('chunk_1_1', hex([['cowslip', 'flowering', 3], ['common_grass', 'vegetative', 6]])))
  })

  it('shows petals in the plant’s own colour, and only while it flowers', () => {
    const [blue] = figures([['wild_bluebell', 'flowering', 1]])
    const [yellow] = figures([['cowslip', 'flowering', 1]])
    const petals = (markup: string) => markup.match(/class="petal" fill="([^"]+)"/)?.[1]
    expect(petals(blue.markup)).toBeTruthy()
    expect(petals(yellow.markup)).toBeTruthy()
    expect(petals(blue.markup)).not.toBe(petals(yellow.markup))
    for (const stage of ['vegetative', 'fruiting', 'dormant']) expect(petals(figures([['wild_bluebell', stage, 1]])[0].markup)).toBeUndefined()
  })

  it('shows which plants struggle, but not those that only wait for a pollinator', () => {
    const tile = (limit?: string) => decodeURIComponent(plantedTile('chunk_1_1', describeHex({
      biomeState: { moisture: 0.6 },
      species: ['white_clover', 'common_grass', 'hawthorn', 'silver_birch', 'lady_fern', 'moss_cushion'].flatMap(speciesId => [{ speciesId, limit }, { speciesId, limit }]),
    })))
    const struggling = (svg: string) => [...svg.matchAll(/data-plant="([^":]+):growing:struggling"/g)].map(match => match[1]).sort()
    expect(struggling(tile('drought'))).toEqual(['common_grass', 'hawthorn', 'lady_fern', 'moss_cushion', 'silver_birch', 'white_clover'])
    expect(struggling(tile())).toEqual([])
    expect(tile('no_pollinator')).toBe(tile())
    // Not by colour alone: every struggling plant but moss leans over.
    expect(tile('drought').match(/class="droop"/g)).toHaveLength(5)
  })

  it('leaves no flowering plant out, however many kinds share the hex', () => {
    const herbs = catalogue.plants.filter(plant => plant.category === 'herb').map(plant => plant.id)
    const drawn = new Set(plants([['common_grass', 'vegetative', 60], ...herbs.map(id => [id, 'flowering', 1] as Patch)]))
    expect(herbs.filter(id => !drawn.has(`${id}:flowering`))).toEqual([])
  })

  it('gives each kind a spot of its own', () => {
    const herbs = catalogue.plants.filter(plant => plant.category === 'herb').slice(0, 15).map(plant => plant.id)
    const petal = (markup: string) => markup.match(/<circle cx="([\d.]+)" cy="([\d.]+)" r="[\d.]+" class="petal"/)!.slice(1).map(Number)
    const spots = figures(herbs.map(id => [id, 'flowering', 1])).map(figure => petal(figure.markup))
    expect(spots).toHaveLength(15)
    for (const [i, a] of spots.entries()) for (const b of spots.slice(i + 1)) expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeGreaterThan(4)
  })

  it('keeps plants in their places as they grow and flower', () => {
    const before = figures([['white_clover', 'flowering', 3], ['cowslip', 'vegetative', 2], ['hawthorn', 'vegetative', 2]])
    const after = figures([['white_clover', 'flowering', 9], ['cowslip', 'flowering', 7], ['hawthorn', 'vegetative', 2]]).map(figure => figure.markup)
    expect(after.length).toBeGreaterThan(before.length)
    for (const { plant, markup } of before) if (!plant.startsWith('cowslip')) expect(after).toContain(markup)
  })
})
