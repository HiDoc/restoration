import { describe, it, expect } from 'vitest'
import { layoutGraph } from '@/game/interactionGraph'

const INFO: Record<string, { name: string; kind: string }> = {
  blackbird: { name: 'Blackbird', kind: 'bird' },
  bumblebee: { name: 'Bumblebee', kind: 'bee' },
  mining_bee: { name: 'Mining Bee', kind: 'bee' },
  clover: { name: 'White Clover', kind: 'herb' },
  bluebell: { name: 'Bluebell', kind: 'herb' },
  hawthorn: { name: 'Hawthorn', kind: 'shrub' },
}

describe('layoutGraph', () => {
  const links = [
    { animal: 'blackbird', plant: 'hawthorn' },
    { animal: 'bumblebee', plant: 'clover' },
    { animal: 'mining_bee', plant: 'bluebell' },
    { animal: 'bumblebee', plant: 'bluebell' },
  ]
  const graph = layoutGraph(links, id => INFO[id], 10)

  it('groups animals under a heading per kind', () => {
    expect(graph.headings).toEqual([{ label: 'Bees', y: 0 }, { label: 'Birds', y: 30 }])
    expect(graph.animals).toEqual([{ id: 'bumblebee', y: 10 }, { id: 'mining_bee', y: 20 }, { id: 'blackbird', y: 40 }])
  })

  it('sets each plant beside its animals without overlapping', () => {
    expect(graph.plants).toEqual([{ id: 'clover', y: 10 }, { id: 'bluebell', y: 20 }, { id: 'hawthorn', y: 40 }])
    expect(graph.height).toBe(50)
  })
})
