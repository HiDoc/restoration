/**
 * The selected hex as the hex card shows it: its story (animals by name only once seen or heard), its latest
 * sample, how the armed seed would fare, the plants that can be tagged and the animals that can be followed, and
 * the collect and cross panels on its plants.
 */
import { computed, ref, watch, type Ref } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import type { InterventionType } from '@/simulation/InterventionManager'
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry'
import { describeHex } from '@/game/hexDescription'
import { speciesInfo } from '@/game/speciesInfo'
import { animalLabel } from '@/game/watching'
import { habitatFit } from '@/game/seeds'
import { sampleReadings, trayWords, type Sample } from '@/game/fieldwork'
import { useKnowledgeStore } from '@/stores/knowledgeStore'
import { useInterventionStore } from '@/stores/interventionStore'

type Place = { x: number; y: number }

export function useHexSelection(world: {
  engine: Ref<SimulationEngine | null>
  viewVersion: Ref<number>
  tick: () => number
  apply: (type: InterventionType, at: Place, data?: Record<string, unknown>, toastFailure?: boolean) => boolean
}) {
  const knowledge = useKnowledgeStore()
  const interventions = useInterventionStore()
  const selected = ref<Place | null>(null)
  const inspected = ref<any>(null)

  function select(place: Place) {
    selected.value = place
    const chunk = world.engine.value?.readChunk(place.x, place.y)
    if (chunk) inspected.value = chunk
  }
  function clear() {
    selected.value = null
    inspected.value = null
  }

  // A fresh view of the selected hex each time the world changes, so everything read from it follows.
  const hex = computed(() => {
    void world.viewVersion.value
    return inspected.value ? (Object.create(inspected.value) as any) : null
  })
  const story = computed(() => hex.value ? describeHex(hex.value, id => {
    const info = speciesInfo(id)
    return info.animal ? { ...info, name: animalLabel(id, knowledge.knowledge) } : info
  }) : null)

  const sample = computed(() => {
    const chunk = hex.value
    const latest: Sample | undefined = chunk?.sample
    if (!latest) return null
    const { rows, changed } = sampleReadings(latest, chunk.biomeState ?? {})
    const dayTicks = 1440 / (world.engine.value?.getConfig().timePerTickMinutes ?? 1440)
    return { day: Math.floor(latest.tick / dayTicks), rows, changed, tray: trayWords(latest, world.tick(), id => speciesInfo(id).name, dayTicks) }
  })

  // With Plant armed, the selected hex says how the chosen seed would fare before anything is spent.
  const plantFit = computed(() => {
    const species = SpeciesRegistry.getInstance().getSpecies(interventions.selectedPlantSpecies)
    return interventions.selectedIntervention === 'plant' && species && hex.value ? habitatFit(species, hex.value) : null
  })

  /** The oldest plant of a species here that is not yet tagged, if any. */
  function untaggedOf(speciesId: string): string | undefined {
    const tags = world.engine.value?.getTags() ?? {}
    let oldest: { id: string; age: number } | undefined
    hex.value?.species.forEach((plant: { id: string; speciesId: string; age: number }) => {
      if (plant.speciesId === speciesId && !tags[plant.id] && (!oldest || plant.age > oldest.age)) oldest = plant
    })
    return oldest?.id
  }
  const taggable = computed(() => (story.value?.plants ?? []).map(plant => plant.id).filter(id => untaggedOf(id)))
  const followable = computed(() =>
    (story.value?.animals ?? []).filter(animal => animal.group !== 'bird' && knowledge.knowledge.species[animal.id]).map(animal => animal.id)
  )

  function applyHere(type: InterventionType, data?: Record<string, unknown>, toastFailure = true): boolean {
    return !!selected.value && world.apply(type, selected.value, data, toastFailure)
  }
  function tagOldest(speciesId: string) {
    const instanceId = untaggedOf(speciesId)
    if (instanceId) applyHere('tag', { instanceId })
  }

  // Seed collecting and hand pollination, on plants the player picks here.
  const showCollect = ref(false)
  const showCross = ref(false)
  const handWork = () => (showCollect.value || showCross.value) && !!world.engine.value
  const plants = computed(() => {
    // Followed while time runs, so a plant that stops flowering leaves the panel.
    void world.viewVersion.value
    const found: any[] = []
    // The panels show individuals with their traits and pollen: read the hex in full.
    const id = hex.value?.id
    if (handWork() && id) world.engine.value!.readChunksDetailed().get(id)?.species.forEach((plant: any) => found.push(plant))
    return found
  })
  const tags = computed(() => (void world.viewVersion.value, handWork() ? world.engine.value!.getTags() : {}))
  function collectFrom(instanceIds: string[]) {
    showCollect.value = false
    applyHere('collect', { instanceIds })
  }
  // The panel stays open when the engine refuses the cross, with the reason, so the picks are not lost.
  const crossError = ref('')
  watch(showCross, () => { crossError.value = '' })
  function crossFrom(data: Record<string, unknown>) {
    if (applyHere('cross', data, false)) showCross.value = false
    else crossError.value = interventions.actionMessage
  }

  return {
    selected, hex, story, sample, plantFit, taggable, followable, select, clear, applyHere, tagOldest,
    showCollect, showCross, plants, tags, crossError, collectFrom, crossFrom,
  }
}
