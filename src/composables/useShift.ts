/**
 * An emptied land: no plant and no living seed. It pauses once with its causes; after Continue it waits for life
 * to return before watching again.
 */
import { reactive } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import { explainShift, type ShiftCause } from '@/game/shift'
import { speciesInfo } from '@/game/speciesInfo'

/** Ticks after founding or loading a world before the land is watched. */
const GRACE = 50

export function useShift(world: { pause: () => void; push: (message: string) => void }) {
  const shift = reactive({ triggered: false, acknowledged: false, sinceTick: 0, causes: [] as ShiftCause[], graceUntil: GRACE })

  function reset(graceUntil = GRACE) {
    shift.graceUntil = graceUntil
    shift.triggered = shift.acknowledged = false
  }

  function check(sim: SimulationEngine, tick: number, totalSpecies: number) {
    if (tick < shift.graceUntil) return
    const seedsLeft = Array.from(sim.readChunks().values()).some(chunk => chunk.seedBank.some(seed => seed.viability > 0))
    if (totalSpecies > 0 || seedsLeft) {
      shift.triggered = shift.acknowledged = false
      return
    }
    if (shift.triggered || shift.acknowledged) return
    world.pause()
    const config = sim.getConfig()
    const seasonTicks = (config.seasonLengthTicks ?? 90) * 1440 / (config.timePerTickMinutes ?? 1440)
    Object.assign(shift, {
      triggered: true,
      sinceTick: tick,
      causes: explainShift(sim.getEventJournal().getAllEvents(), tick - seasonTicks, id => speciesInfo(id).name),
    })
    world.push('The land has emptied: an ecosystem shift.')
  }

  function acknowledge() {
    shift.triggered = false
    shift.acknowledged = true
  }

  return { shift, reset, check, acknowledge }
}
