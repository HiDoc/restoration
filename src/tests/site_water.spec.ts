import { describe, expect, it } from 'vitest'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { elevationOf, phOf, siteById } from '@/game/sites'

// Moisture marsh plants need (Purple Loosestrife, Meadowsweet, Alder all start near here).
const WET = 0.6

/** Share of hex-weeks over two years that a site's ground is as wet as a marsh: everywhere, and on its upper half. */
function wetShare(siteId: string): { all: number; upper: number } {
  const site = siteById(siteId)!
  const { width, height, seed } = site.world
  const engine = new SimulationEngine({
    worldWidth: width, worldHeight: height, chunkSize: 32, tickRate: 10, masterSeed: seed,
    maxActiveChunks: width * height, seasonLengthTicks: 90, timePerTickMinutes: 1440, site: site.id,
  })
  engine.applyScenarioConditions({ biomeStates: site.conditions, elevation: elevationOf(site), ph: phOf(site), establishedSpecies: site.established, initialSpecies: site.established })
  const count = { all: [0, 0], upper: [0, 0] }
  for (let week = 0; week < 104; week++) {
    engine.advance(7)
    const hexes = [...engine.readChunks().values()]
    const middle = (Math.min(...hexes.map(h => h.elevation)) + Math.max(...hexes.map(h => h.elevation))) / 2
    for (const chunk of hexes) {
      const wet = chunk.biomeState.moisture + (chunk.biomeState.standingWater ?? 0) >= WET ? 1 : 0
      count.all[0] += wet; count.all[1] += 1
      if (chunk.elevation > middle) { count.upper[0] += wet; count.upper[1] += 1 }
    }
  }
  return { all: count.all[0] / count.all[1], upper: count.upper[0] / count.upper[1] }
}

describe('the ground of each site', () => {
  it('drains by its soil, and groundwater wells up in the lowest ground', () => {
    const [chalk, meadow, hollow] = ['chalk', 'meadow', 'wetland'].map(wetShare)
    // Chalk driest, the clay hollow wettest.
    expect(chalk.all).toBeLessThan(meadow.all)
    expect(meadow.all).toBeLessThan(hollow.all)
    // Chalk's upper slope almost never wet: only its foot, where the winterbourne rises.
    expect(chalk.upper).toBeLessThan(0.05)
    // Loam's upper slopes wet mostly in winter.
    expect(meadow.upper).toBeGreaterThan(0.1)
    expect(meadow.upper).toBeLessThan(0.4)
  }, 60_000)
})
