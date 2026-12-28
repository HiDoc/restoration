import { describe, it, expect } from 'vitest'
import { conflicts, lossCause } from '@/game/conflicts'

const hex = (id: string, plants: Array<[string, number, string?]>, shrubCover = 0) => ({
  id,
  biomeState: { shrubCover },
  species: plants.flatMap(([speciesId, n, limit]) => Array.from({ length: n }, () => ({ speciesId, limit, biomass: 0.2 }))),
})

describe('conflicts', () => {
  it('see scrub shading a meadow, but not in a wood', () => {
    const map = [hex('a', [['hawthorn', 2], ['yarrow', 4]], 0.5), hex('b', [['hawthorn', 1], ['yarrow', 5]], 0.2)]
    expect(conflicts(map, 'meadow')).toEqual([{ id: 'scrub', hexes: ['a'], text: 'Scrub is shading 1 hex: coppice the shrubs, and cut hay to keep their seedlings down.' }])
    expect(conflicts(map, 'woodland')).toEqual([])
  })

  it('see one plant taking over a hex by weight, with the remedy the habitat calls for', () => {
    const map = [hex('a', [['yarrow', 7], ['cowslip', 1]]), hex('b', [['yarrow', 3]])]
    expect(conflicts(map, 'meadow')[0].text).toBe('Yarrow is taking over 1 hex: cut hay, which takes the tallest plants down most.')
    expect(conflicts(map, 'woodland')[0].text).toBe('Yarrow is taking over 1 hex: sow other plants among it. Where a hex is full, a patch is cleared for the seed.')
    // Many small plants of one kind do not outweigh a few tall ones.
    const light = { id: 'c', species: [...Array.from({ length: 7 }, () => ({ speciesId: 'yarrow', biomass: 0.05 })), { speciesId: 'cowslip', biomass: 0.5 }] }
    expect(conflicts([light], 'meadow')).toEqual([])
  })

  it('see flowers held back by shade and plants drowning, the most widespread first', () => {
    const map = [
      hex('a', [['english_oak', 1], ['primrose', 3, 'shade']]),
      hex('b', [['yarrow', 2, 'waterlogging']]),
      hex('c', [['cowslip', 2, 'waterlogging'], ['yarrow', 1]]),
    ]
    expect(conflicts(map, 'woodland').map(c => [c.id, c.hexes])).toEqual([['drowning', ['b', 'c']], ['shade', ['a']]])
  })
})

describe('lossCause', () => {
  const scrub = conflicts([hex('a', [['hawthorn', 3], ['yarrow', 3]], 0.6)], 'meadow')
  it('names a hazard of the past year first, else the worst conflict', () => {
    expect(lossCause({ droughtYear: true, damFailed: true }, scrub)).toContain('drought year')
    expect(lossCause({ droughtYear: false, damFailed: true }, scrub)).toContain('dam failed')
    expect(lossCause({ droughtYear: false, damFailed: false }, scrub)).toBe(scrub[0].text)
  })
})
