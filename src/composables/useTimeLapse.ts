/**
 * Advancing a week, or to the first day of the next season, as a short time-lapse, then a digest of what changed:
 * new sightings, flowers and seed, plants that spread or declined, rare events.
 */
import { computed, ref } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import { buildDigest, type DigestLine } from '@/game/digest'
import { speciesInfo } from '@/game/speciesInfo'

export const DIGEST_ICONS: Record<DigestLine['icon'], string> = {
  season: 'icon-leaf',
  sighting: 'icon-observe',
  arrival: 'icon-pollinators',
  interaction: 'icon-diversity',
  corridor: 'icon-restore',
  rare: 'icon-vitality',
  flower: 'icon-plants',
  seed: 'icon-diversity',
  spread: 'icon-vitality',
  decline: 'icon-observe',
  lost: 'icon-observe',
  weather: 'icon-moisture',
  more: 'icon-journal',
}
// Ticks advanced per animation frame, so a week or season plays out as a short time-lapse.
const TICKS_PER_FRAME = { week: 2, season: 6 } as const

export function useTimeLapse(world: {
  engine: () => SimulationEngine | null
  /** Time cannot move on (an ecosystem shift to acknowledge, an engine failure). */
  halted: () => boolean
  failed: () => boolean
  pause: () => void
  refresh: () => void
  days: () => number
  season: () => string
  seasonLabel: () => string
  animalName: (id: string) => string
  inspect: (place: { x: number; y: number }) => void
}) {
  const advancing = ref<null | 'week' | 'season'>(null)
  const digest = ref<null | { title: string; lines: DigestLine[] }>(null)
  const timeBlocked = computed(() => !!advancing.value || world.halted())

  function population(): Map<string, number> {
    const counts = new Map<string, number>()
    world.engine()?.readChunks().forEach(chunk => chunk.species.forEach(plant => counts.set(plant.speciesId, (counts.get(plant.speciesId) ?? 0) + 1)))
    return counts
  }

  function advanceTime(span: 'week' | 'season') {
    const sim = world.engine()
    if (!sim || timeBlocked.value) return
    world.pause()
    const seasonDays = sim.getConfig().seasonLengthTicks ?? 90
    const day = Math.floor(world.days())
    const days = span === 'week' ? 7 : seasonDays - (day % seasonDays)
    const ticksPerDay = 1440 / (sim.getConfig().timePerTickMinutes ?? 1440)
    const startTick = sim.getCurrentTick()
    const targetTick = startTick + days * ticksPerDay
    const before = { season: world.season(), population: population() }
    advancing.value = span

    const frame = () => {
      for (let i = 0; i < TICKS_PER_FRAME[span] && sim.getCurrentTick() < targetTick && !world.failed(); i++) sim.update()
      world.refresh()
      if (sim.getCurrentTick() < targetTick && !world.failed()) {
        requestAnimationFrame(frame)
        return
      }
      advancing.value = null
      digest.value = {
        title: span === 'week' ? 'A week passes' : `${world.seasonLabel()} arrives`,
        lines: buildDigest({
          events: sim.getEventJournal().getAllEvents().filter(event => event.tick > startTick),
          seasonBefore: before.season,
          seasonAfter: world.season(),
          populationBefore: before.population,
          populationAfter: population(),
          nameOf: id => speciesInfo(id).name,
          animalName: world.animalName,
        }),
      }
    }
    requestAnimationFrame(frame)
  }

  /** Close the digest and open the hex a line is about. */
  function inspectDigestLine(chunkId: string) {
    const [, x, y] = chunkId.split('_').map(Number)
    digest.value = null
    world.inspect({ x, y })
  }

  return { advancing, digest, timeBlocked, advanceTime, inspectDigestLine }
}
