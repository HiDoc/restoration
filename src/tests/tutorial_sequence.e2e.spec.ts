import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useTutorialStore } from '@/stores/tutorialStore'
import { announcements } from '@/game/announce'

const saved = () => JSON.parse(localStorage.getItem('ecosim-tutorial-state') ?? 'null')

describe('the first hour', () => {
  let store: ReturnType<typeof useTutorialStore>

  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
    store = useTutorialStore()
    store.initializeTutorial()
  })
  afterEach(() => localStorage.clear())

  it('welcomes a new player once', () => {
    expect(store.showWelcomeModal).toBe(true)
    store.startTutorial()
    expect(saved()).toMatchObject({ hasSeenWelcome: true, enabled: true })
    setActivePinia(createPinia())
    const again = useTutorialStore()
    again.initializeTutorial()
    expect(again.showWelcomeModal).toBe(false)
  })

  it('tells each lesson once, for every site, and remembers the choice of no pointers', () => {
    store.skipTutorial()
    store.markLearned('listen_1')
    expect(saved()).toMatchObject({ enabled: false, learned: ['listen_1'] })
    setActivePinia(createPinia())
    const again = useTutorialStore()
    again.initializeTutorial()
    expect(again.enabled).toBe(false)
    expect(again.learned.has('listen_1')).toBe(true)
    again.setPointers(true)
    expect(saved().enabled).toBe(true)
  })
})

describe('grouped announcements', () => {
  it('say several discoveries of a kind in one line', () => {
    const lines = announcements([
      { kind: 'species', id: 'white_clover' },
      { kind: 'species', id: 'hawthorn' },
      { kind: 'species', id: 'wild_bluebell' },
      { kind: 'species', id: 'yarrow' },
      { kind: 'interaction', animal: 'buff_tailed_bumblebee', plant: 'white_clover' },
      { kind: 'heard', id: 'greenfinch' },
    ])
    expect(lines.map(line => line.text)).toEqual([
      '4 new in your Codex: White Clover, Common Hawthorn, Bluebell and 1 more',
      'Heard, not yet seen: European Greenfinch',
      'New interaction: Buff-tailed Bumblebee ↔ White Clover',
    ])
    expect(lines[0].opens).toBe('plant')
  })
})
