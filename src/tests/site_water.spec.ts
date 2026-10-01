import { describe, expect, it } from 'vitest'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { elevationOf, phOf, siteById } from '@/game/sites'

// Moisture marsh plants need (Purple Loosestrife, Meadowsweet, Alder all start near here).
const WET = 0.6

/** Share of hex-weeks over two years that a site's ground is as wet as a marsh. */
function wetShare(siteId: string): number {
  const site = siteById(siteId)!
  const { width, height, seed } = site.world
  const engine = new SimulationEngine({
    worldWidth: width, worldHeight: height, chunkSize: 32, tickRate: 10, masterSeed: seed,
    maxActiveChunks: width * height, seasonLengthTicks: 90, timePerTickMinutes: 1440, site: site.id,
  })
  engine.applyScenarioConditions({ biomeStates: site.conditions, elevation: elevationOf(site), ph: phOf(site), establishedSpecies: site.established, initialSpecies: site.established })
  let wet = 0, total = 0
  for (let week = 0; week < 104; week++) {
    engine.advance(7)
    for (const chunk of engine.readChunks().values()) {
      total += 1
      if (chunk.biomeState.moisture + (chunk.biomeState.standingWater ?? 0) >= WET) wet += 1
    }
  }
  return wet / total
}

describe('the ground of each site', () => {
  it('drains by its soil: chalk seldom wet, loam wet in winter, the clay hollow wet most of the time', () => {
    const [chalk, meadow, hollow] = ['chalk', 'meadow', 'wetland'].map(wetShare)
    expect(chalk).toBeLessThan(0.1)
    expect(meadow).toBeGreaterThan(0.15)
    expect(meadow).toBeLessThan(0.5)
    expect(hollow).toBeGreaterThan(meadow * 1.5)
  }, 60_000)
})
