import { describe, expect, it } from 'vitest'
import { conflicts } from '@/game/conflicts'
import { hexMarks } from '@/game/mapMarks'

describe('hexMarks', () => {
  it('marks exactly the hexes the named trouble holds', () => {
    const hex = (id: string, shrubCover: number) => ({ id, biomeState: { shrubCover }, species: [{ speciesId: 'hawthorn' }] })
    const [worst] = conflicts([hex('a', 0.6), hex('b', 0), hex('c', 0.5)], 'meadow')
    const marks = hexMarks({}, [], 0, worst)
    expect(Object.keys(marks)).toEqual(['a', 'c'])
    expect(marks.a.trouble).toBe(worst.text)
    expect(hexMarks({}, [], 0)).toEqual({})
  })
})
