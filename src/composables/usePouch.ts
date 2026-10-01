/** The seed pouch as the player chooses from it: one line per species and the site its seed came from. */
import { computed } from 'vue'
import { pouchOptions, type PouchOption } from '@/game/seeds'
import { siteById } from '@/game/sites'
import { speciesInfo } from '@/game/speciesInfo'
import { useInterventionStore } from '@/stores/interventionStore'
import { useKnowledgeStore } from '@/stores/knowledgeStore'

export function usePouch() {
  const interventions = useInterventionStore()
  const knowledge = useKnowledgeStore()

  const pouch = computed(() =>
    pouchOptions(interventions.pouchByOrigin, id => knowledge.knowledge.names[id] ?? speciesInfo(id).name, id => siteById(id)?.name ?? id)
  )
  // The chosen line: a species, and the site its seed came from when the pouch holds several.
  const choice = computed({
    get: () => pouch.value.find(o => o.speciesId === interventions.selectedPlantSpecies && o.origin === interventions.selectedPlantOrigin)?.key
      ?? pouch.value.find(o => o.speciesId === interventions.selectedPlantSpecies)?.key,
    set: key => {
      const option = pouch.value.find(o => o.key === key)
      if (!option) return
      interventions.selectedPlantSpecies = option.speciesId
      interventions.selectedPlantOrigin = option.origin
    },
  })
  /** The site the chosen seed came from, sown with it. */
  const origin = () => pouch.value.find(o => o.key === choice.value)?.origin

  /** Choose a line and arm Plant. */
  function sow(line: PouchOption) {
    choice.value = line.key
    interventions.selectIntervention('plant')
  }
  function toggle(type: 'plant' | 'irrigate' | 'cleanse') {
    interventions.selectIntervention(interventions.selectedIntervention === type ? null : type)
  }

  return { pouch, choice, origin, sow, toggle }
}
