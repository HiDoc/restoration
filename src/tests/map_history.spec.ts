import { describe, expect, it } from 'vitest'
import { computed } from 'vue'
import { useMapHistory } from '@/composables/useMapHistory'
import { describeHex } from '@/game/hexDescription'

describe('useMapHistory', () => {
  it('remembers what grew and lived in a hex, even after it is gone', () => {
    const plant = (stage: string) => ({ speciesId: 'white_clover', phenologyStage: stage, reproductiveOutput: 0 })
    const chunk = {
      id: 'chunk_0_0', x: 0, y: 0, biomeState: { moisture: 0.6 },
      species: new Map([['a', plant('flowering')], ['b', plant('vegetative')]]),
      fauna: { buff_tailed_bumblebee: 3 } as Record<string, number>,
    }
    const before = describeHex(chunk)
    const history = useMapHistory(computed(() => [chunk]))
    history.capture(12)

    chunk.species.clear()
    chunk.fauna = {}
    history.scrub(0)

    expect(before.plants).toHaveLength(1)
    expect(describeHex(history.grid.value[0])).toEqual(before)
  })
})
