/**
 * Watching in a hex: photographing a plant or animal, listening, looking closely at fungi, noting firsts in the
 * calendar, and following a pollinator from flower to flower. Each teaches the Codex something.
 */
import { computed, ref, type Ref } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import type { Season } from '@/simulation/SpeciesRegistry'
import { useKnowledgeStore } from '@/stores/knowledgeStore'
import { animalLabel, fruitingBodies, listen, photograph, visibleFirsts } from '@/game/watching'
import { describeHex } from '@/game/hexDescription'
import { speciesInfo } from '@/game/speciesInfo'
import { mostCommon } from '@/game/causes'
import type { Discovery, Photo } from '@/game/knowledge'
import type { CodexTab } from '@/game/codex'
import { HABITAT_WORDS, SPRITE_ICON } from '@/components/simulation/habitatLook'
import { useFollow } from './useFollow'

const PHASE_WORDS = { flower: 'first flower', fruit: 'first fruit', arrival: 'first arrival' } as const

export function useWatching(world: {
  engine: Ref<SimulationEngine | null>
  /** The selected hex, as the map shows it. */
  hex: () => any
  selected: Ref<{ x: number; y: number } | null>
  site: () => string
  /** Day of the year, the year, and the season. */
  day: () => number
  year: () => number
  season: () => Season
  notify: (icon: string, text: string, opens?: CodexTab | 'journal') => void
  announce: (found: Discovery[]) => void
  /** The player did something a goal may wait for. */
  noted: (action: string) => void
  pause: () => void
}) {
  const knowledge = useKnowledgeStore()
  const hexes = () => [...(world.engine.value?.readChunks().values() ?? [])] as any[]
  const now = () => world.engine.value?.getCurrentTick() ?? 0

  const lastPhoto = ref<Photo | null>(null)
  function takePhoto(subject: string) {
    const chunk = world.hex()
    if (!chunk || !world.engine.value) return
    const photo: Photo = {
      subject,
      ...photograph(chunk, subject, Math.random),
      habitat: describeHex(chunk).habitat,
      site: world.site(),
      tick: now(),
      when: `day ${world.day()} of year ${world.year()}`,
    }
    world.announce(knowledge.photographed(photo, chunk.id))
    lastPhoto.value = photo
  }

  function listenHere() {
    if (!world.selected.value || !world.engine.value) return
    const heard = listen(hexes(), world.selected.value)
    const found = knowledge.listenedTo(heard, now())
    world.noted('listen')
    world.notify('icon-observe', heard.length
      ? `You hear ${heard.map(id => animalLabel(id, knowledge.knowledge)).filter((name, i, all) => all.indexOf(name) === i).join(', ')}.`
      : 'Only the wind. Nothing calls or hums nearby.')
    world.announce(found)
  }

  // Fungi fruiting in the selected hex: unnamed until the player has inspected that fungus once.
  const fungiHere = computed(() =>
    (world.hex()?.fruiting ?? []).map((id: string) => (knowledge.knowledge.species[id] ? speciesInfo(id).name : 'unfamiliar mushrooms'))
      .filter((name: string, i: number, all: string[]) => all.indexOf(name) === i)
  )
  function inspectFungiHere() {
    const chunk = world.hex()
    if (!chunk || !world.engine.value) return
    const bodies = fruitingBodies(chunk)
    const found = knowledge.inspectedFungi(bodies, world.season(), now(), chunk.id)
    world.notify('icon-observe', bodies.map(b => `${speciesInfo(b.fungus).name}${b.hosts.length ? `, with ${b.hosts.map(id => speciesInfo(id).name).join(' and ')}` : ''}`).join('; ') + '.', 'fungus')
    world.announce(found)
  }

  function noteHere() {
    const chunk = world.hex()
    if (!chunk) return
    const noted = visibleFirsts(chunk, knowledge.knowledge)
      .filter(first => knowledge.noted(world.site(), first.species, world.year(), first.phase, world.day()))
      .map(first => `${PHASE_WORDS[first.phase]} of ${speciesInfo(first.species).name}`)
    world.notify('icon-journal', noted.length ? `Noted in the calendar: ${noted.join(', ')}.` : 'Nothing here is new to your calendar this year.', 'journal')
  }

  const follow = useFollow({
    hexes,
    kept: (animal, plant, hex) => world.announce(knowledge.followed(animal, plant, now(), hex.id)),
    ended: (animal, full, visited, why) => {
      const name = speciesInfo(animal).name
      if (full) {
        // Where it kept to: the habitat most of its landings were in.
        const habitat = HABITAT_WORDS[mostCommon(visited.map(hex => describeHex(hex as any).habitat))!]
        knowledge.keptUpWith(animal, habitat)
        world.notify('icon-pollinators', `You kept up with the ${name} to the end. It keeps to ${habitat}; the Codex notes it.`, 'pollinator')
      } else if (why) {
        world.notify('icon-observe', `${why} ${visited.length ? `You saw the ${name} feed ${visited.length} ${visited.length === 1 ? 'time' : 'times'}.` : ''}`.trim())
      }
    },
  })
  // The followed insect in flight, drawn with its group's sprite (butterflies as a plain marker).
  const followFlight = computed(() => follow.flight.value && { ...follow.flight.value, icon: SPRITE_ICON[speciesInfo(follow.animal.value!).kind] })
  function startFollow(animal: string) {
    if (!world.selected.value) return
    world.pause()
    follow.start(animal, world.selected.value)
  }

  /** A moth trap left out overnight: the moths of the hex and around, seen at last in the morning. */
  function trapHere() {
    if (!world.selected.value || !world.engine.value) return
    const caught = listen(hexes(), world.selected.value).filter(id => speciesInfo(id).kind === 'moth')
    world.notify('icon-pollinators', caught.length
      ? `In the trap by morning: ${caught.map(id => speciesInfo(id).name).join(', ')}. Moths carry pollen by night; let them go where you found them.`
      : 'The trap is empty by morning. Moths come to night-scented flowers, from late spring to autumn.', 'pollinator')
    world.announce(caught.flatMap(id => knowledge.sighted(id, now(), world.hex()?.id)))
  }

  return { lastPhoto, takePhoto, listenHere, trapHere, fungiHere, inspectFungiHere, noteHere, follow, followFlight, startFollow }
}
