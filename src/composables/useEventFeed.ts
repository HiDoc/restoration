/**
 * Recent Events: what the engine journalled since the last look (sprouting, deaths and their causes, the beaver's
 * work, weather), with the notes some of it deserves: a tagged plant's death, a germination tray, a rare event.
 */
import { computed, ref, type Ref } from 'vue'
import { EventType } from '@/simulation/EventJournal'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import { speciesInfo } from '@/game/speciesInfo'
import { CAUSES } from '@/game/causes'
import { deathNote } from '@/game/journal'
import { describeRareEvent } from '@/game/rareEvents'
import { groupEvents } from '@/game/glance'
import type { Discovery } from '@/game/knowledge'
import type { ToastOpens } from './useToasts'

type Entry = { id: number; message: string; timeLabel: string; tick: number }
const KEPT = 200
const WEATHER_EMOJI: Record<string, string> = { storm: '⛈️', drought: '☀️', heat_wave: '🔥', cold_snap: '❄️', wind_storm: '🌬️', fog: '🌫️' }

export function useEventFeed(world: {
  now: () => number
  notify: (icon: string, text: string, opens?: ToastOpens) => void
  announce: (found: Discovery[]) => void
  /** The beaver seen felling a plant: a link learned. */
  sawFelling: (plant: string, tick: number, chunkId?: string) => Discovery[]
  showAll: Ref<boolean>
}) {
  const events = ref<Entry[]>([])
  let lastId = 0
  // Journal events already read, by tick; a new world or a loaded one starts from its current day.
  let readUntil = -1
  const seenWeather = new Set<string>()

  function push(message: string, tick = world.now()) {
    events.value.push({ id: ++lastId, message, timeLabel: `T${tick}`, tick })
    if (events.value.length > KEPT) events.value.splice(0, events.value.length - KEPT)
  }

  function clear() {
    events.value = []
    lastId = 0
    readUntil = -1
    seenWeather.clear()
  }

  /** Read what the engine journalled since the last look; every birth and death goes in, even in a time-lapse. */
  function read(sim: SimulationEngine) {
    const tick = sim.getCurrentTick()
    if (readUntil < 0) readUntil = tick
    const where = (chunkId?: string) => (chunkId ? ` in (${chunkId.split('_').slice(1).join(',')})` : '')
    for (const event of sim.getEventJournal().getAllEvents()) {
      if (event.tick <= readUntil) continue
      const name = event.data?.speciesId ? speciesInfo(event.data.speciesId).name : ''
      if (event.type === EventType.SPECIES_SPAWN) {
        push(`${event.data.speciesId.startsWith('hybrid_') ? `Hybrid ${name}` : name} sprouted${where(event.chunkId)}`, event.tick)
      } else if (event.type === EventType.SPECIES_DIE) {
        const cause = CAUSES[event.data?.cause]?.noun
        push(`${name} died${where(event.chunkId)}${cause ? ` of ${cause}` : ''}`, event.tick)
      } else if (event.type === EventType.TAGGED_DIED) {
        const tag = sim.getTags()[event.data.instanceId]
        if (tag) world.notify('icon-journal', deathNote(tag, speciesInfo(tag.speciesId).name, event.data.cause, event.data.ageDays), 'journal')
      } else if (event.type === EventType.TRAY_READY) {
        const species: string[] = event.data?.species ?? []
        const from = `the germination tray of soil from (${event.chunkId?.split('_').slice(1).join(', ')})`
        world.notify('icon-plants', species.length ? `In ${from}, ${species.map(id => speciesInfo(id).name).join(', ')} came up.` : `Nothing came up in ${from}.`)
      } else if (event.type === EventType.BEAVER_FELLED) {
        world.announce(world.sawFelling(event.data.speciesId, event.tick, event.chunkId))
        push(`The beaver felled a ${name}${where(event.chunkId)}${event.data?.coppiced ? '; it will grow back from the stump' : ''}`, event.tick)
      } else if (event.type === EventType.BEAVER_LEFT) {
        world.notify('icon-observe', 'The beaver has left: nothing it eats grows near its lodge any more. Untended, its dam will fail within a year.')
      } else if (event.type === EventType.RARE_EVENT) {
        world.notify('icon-vitality', describeRareEvent(event.data, id => speciesInfo(id).name))
      }
    }
    readUntil = tick
  }

  /** Weather fronts, each noted once. */
  function readWeather(sim: SimulationEngine) {
    for (const ev of sim.getActiveWeatherEvents()) {
      const key = `${ev.type}-${ev.centerX}-${ev.centerY}-${ev.startTick}`
      if (seenWeather.has(key)) continue
      seenWeather.add(key)
      push(`${WEATHER_EMOJI[ev.type] ?? '⛅'} ${ev.type.replace(/_/g, ' ')} near (${ev.centerX},${ev.centerY})`)
    }
  }

  // Engine messages lead with an emoji; the kit icon from `eventIcon` replaces it.
  const recent = computed(() => {
    const tidy = (message: string) => {
      const text = message.replace(/^[^\p{L}\p{N}]+/u, '')
      return text.charAt(0).toUpperCase() + text.slice(1)
    }
    const grouped = groupEvents(events.value.slice(-60).map(event => ({ ...event, message: tidy(event.message) })))
    return grouped.slice(world.showAll.value ? -12 : -5).reverse()
  })

  return { events, push, clear, read, readWeather, recent }
}

/** The kit icon for an event, by what it is about. */
export function eventIcon(message: string): string {
  if (/rain|water|drought|moist/i.test(message)) return 'icon-moisture'
  if (/bird/i.test(message)) return 'icon-birds'
  if (/pollinat|bee/i.test(message)) return 'icon-pollinators'
  if (/pollut|died|death|collapse|extinct/i.test(message)) return 'icon-pollution'
  return 'icon-leaf'
}
