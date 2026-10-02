import { describe, it, expect } from 'vitest'
import { siteEnding } from '@/game/siteEnding'

const survey = (coveredHexes: number, plantKinds: number, pollinatorKinds: number, birdKinds: number) => ({ hexes: 36, coveredHexes, plantKinds, pollinatorKinds, birdKinds, habitatShare: 1 })
const tag = (taggedTick: number, died = false) => ({ label: `#${taggedTick}`, speciesId: 'yarrow', taggedTick, reason: 'planted' as const, seedsSet: 0, descendants: 0, ...(died ? { died: { tick: 50, cause: 'drought', ageDays: 40 } } : {}) })

describe('siteEnding', () => {
  it('tells the site then and now, what the player did and the way on', () => {
    const ending = siteEnding({
      name: 'The Old Meadow', first: survey(9, 5, 0, 0), now: survey(36, 34, 3, 7),
      tags: [tag(10, true), tag(20), tag(30)], crosses: 2, noted: 1, beaver: true, keepsake: ['Yarrow', 'Cowslip'],
      next: 'Felled Wood', dayTicks: 1, tick: 400,
    })
    expect(ending.title).toBe('The Old Meadow is restored')
    expect(ending.lines.map(line => line.text)).toEqual([
      'When you came: plants in 9 of 36 hexes, 5 kinds of plant, no pollinators, no birds.',
      'Now: plants in 36 of 36 hexes, 34 kinds of plant, 3 kinds of pollinator, 7 kinds of bird.',
      'You sowed 3 plants that came up; 2 still grow. The oldest, #20, is 380 days old.',
      'Your notebook holds 2 crosses.',
      '1 first noted in your calendar.',
      'The beaver you let go reshaped the water: its dam is part of the land now.',
      'You keep seed from its own soil: Yarrow and Cowslip.',
      'Felled Wood is open to you: choose it under Sites. The Old Meadow stays open for your experiments.',
    ])
  })

  it('leaves out what the player did not do', () => {
    const ending = siteEnding({ name: 'Chalk Pit', first: survey(3, 2, 0, 0), now: survey(30, 14, 2, 3), tags: [], crosses: 0, noted: 0, beaver: false, keepsake: [], dayTicks: 1, tick: 0 })
    expect(ending.lines).toHaveLength(3)
    expect(ending.lines[2].text).toBe('Chalk Pit stays open for your experiments.')
  })
})
