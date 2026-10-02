import { describe, it, expect, vi } from 'vitest'
import { useToasts } from '@/composables/useToasts'

describe('toasts', () => {
  it('keeps rewards on screen through a burst of discoveries', () => {
    vi.useFakeTimers()
    const { toasts, notify, reward } = useToasts()
    reward('icon-plants', 'First Sowing done.')
    for (const n of [1, 2, 3, 4]) notify('icon-observe', `Discovery ${n}`)
    expect(toasts.value.map(t => t.text)).toEqual(['First Sowing done.', 'Discovery 3', 'Discovery 4'])
    for (const n of [1, 2, 3]) reward('icon-plants', `Reward ${n}`)
    expect(toasts.value.map(t => t.text)).toEqual(['Reward 1', 'Reward 2', 'Reward 3'])
    vi.advanceTimersByTime(5000)
    expect(toasts.value).toEqual([])
    vi.useRealTimers()
  })
})
