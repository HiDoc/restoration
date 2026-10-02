import { describe, it, expect } from 'vitest'
import { lacks } from '@/game/lacks'

const hex = (x: number, y: number, plants: Array<{ speciesId: string; limit?: string }> = []) => ({ x, y, species: plants })
// A 4×1 strip: plants at the west end, bare ground two hexes away.
const strip = (plants: Array<{ speciesId: string; limit?: string }>) => [hex(0, 0, plants), hex(1, 0), hex(2, 0), hex(3, 0)]

describe('lacks', () => {
  it('names bare ground beyond seed, struggling plants, a season without flowers and no food for birds', () => {
    const found = lacks(strip([{ speciesId: 'primrose', limit: 'too_dry' }, { speciesId: 'primrose' }]), undefined, 4)
    expect(found.map(lack => lack.id)).toEqual(['reach', 'struggle', 'flowers', 'fruit'])
    expect(found[0].text).toBe('2 bare hexes lie beyond the reach of seed: sow there.')
    // Nothing in the catalogue flowers in autumn, so only summer is named.
    expect(found[2].text).toBe('Nothing here flowers for insects in summer: sow a plant that does.')
  })

  it('puts first what the next stage needs, and stops naming a gap once it is closed', () => {
    const plants = [{ speciesId: 'primrose' }]
    expect(lacks(strip(plants), 'birds')[0].id).toBe('fruit')
    expect(lacks(strip(plants), 'pollinators')[0].id).toBe('flowers')
    const fed = lacks([hex(0, 0, [{ speciesId: 'hawthorn' }, { speciesId: 'common_knapweed' }])], 'birds', 4)
    expect(fed).toEqual([])
  })

  it('names struggle only when it marks a quarter of the planted ground', () => {
    const map = [0, 1, 2, 3, 4].map(x => hex(x, 0, [{ speciesId: 'hawthorn', limit: x === 0 ? 'too_dry' : undefined }, { speciesId: 'common_knapweed' }]))
    expect(lacks(map, undefined, 4).map(lack => lack.id)).not.toContain('struggle')
    map[1] = hex(1, 0, [{ speciesId: 'hawthorn', limit: 'too_dry' }])
    expect(lacks(map, undefined, 4).map(lack => lack.id)).toContain('struggle')
  })

  it('says nothing about flowers or fruit on a site with no plants yet', () => {
    expect(lacks([hex(0, 0), hex(1, 0)], undefined, 4).map(lack => lack.id)).toEqual(['reach'])
  })
})
