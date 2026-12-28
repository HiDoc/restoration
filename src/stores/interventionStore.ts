/**
 * Pinia store for player interventions: the seed pouch, the armed intervention and cooldowns.
 */

import { defineStore } from 'pinia';
import { ref, shallowRef, type Ref } from 'vue';
import { InterventionManager, type InterventionType } from '@/simulation/InterventionManager';
import type { SimulationEngine, PlayerIntervention } from '@/simulation/SimulationEngine';
import { speciesInfo } from '@/game/speciesInfo';

export const useInterventionStore = defineStore('intervention', () => {
  const manager: Ref<InterventionManager | null> = ref(null);
  const engine = shallowRef<SimulationEngine | null>(null);

  /** Seeds in hand per species, mirrored from the engine after every change. */
  const seeds = ref<Record<string, number>>({});
  const selectedIntervention: Ref<InterventionType | null> = ref(null);
  const selectedPlantSpecies = ref('');
  /** The site the seed to plant was set on ("" for packet seed); undefined plants whichever comes first. */
  const selectedPlantOrigin = ref<string | undefined>();
  const pouchByOrigin = ref<Record<string, Record<string, number>>>({});
  const actionMessage = ref('');
  const observedTick = ref(0);
  let engineVersion = 0;

  function refreshSeeds() {
    seeds.value = { ...(engine.value?.getInventory() ?? {}) };
    pouchByOrigin.value = { ...(engine.value?.getPouch() ?? {}) };
    if (!seeds.value[selectedPlantSpecies.value]) selectedPlantSpecies.value = Object.keys(seeds.value)[0] ?? '';
    const origin = selectedPlantOrigin.value;
    if (origin !== undefined && !pouchByOrigin.value[selectedPlantSpecies.value]?.[origin]) selectedPlantOrigin.value = undefined;
  }

  function isOnCooldown(type: InterventionType): boolean {
    return manager.value?.isOnCooldown(type, observedTick.value) ?? false;
  }

  function getRemainingCooldown(type: InterventionType): number {
    return manager.value?.getRemainingCooldown(type, observedTick.value) ?? 0;
  }

  function initialize(simulationEngine: SimulationEngine) {
    const version = ++engineVersion;
    engine.value = simulationEngine;
    observedTick.value = simulationEngine.getCurrentTick();
    simulationEngine.onTick(tick => {
      if (version === engineVersion) observedTick.value = tick;
    });
    manager.value = new InterventionManager();
    simulationEngine.interventionManager = manager.value;
    refreshSeeds();
  }

  /** The pouch the player carried in from another site replaces this world's. */
  function carryPouch(pouch: unknown[]) {
    engine.value?.importPouch(pouch);
    refreshSeeds();
  }

  /** Seeds for the pouch: the starter packet and rewards. */
  function addSeeds(counts: Record<string, number>) {
    engine.value?.addSeeds(counts);
    refreshSeeds();
  }

  /** A restored site's keepsake: seed it set itself, of its commonest kinds; returns the names it brought. */
  function saveSeed(kinds: number, perKind: number): string[] {
    const before = seeds.value;
    engine.value?.saveSeed(kinds, perKind);
    refreshSeeds();
    return Object.keys(seeds.value).filter(id => seeds.value[id] > (before[id] ?? 0)).map(id => speciesInfo(id).name);
  }

  function collectedMessage(before: Record<string, number>): string {
    const gained = Object.entries(seeds.value)
      .filter(([id, count]) => count > (before[id] ?? 0))
      .map(([id, count]) => `${count - (before[id] ?? 0)} ${speciesInfo(id).name}`);
    return `Collected ${gained.join(', ')} seed.`;
  }

  function strandlineMessage(before: Record<string, number>): string {
    return collectedMessage(before).replace('Collected', 'On the strandline: found');
  }

  /** Why an intervention the engine accepted in principle did not take in that hex. */
  function failureMessage(intervention: PlayerIntervention): string {
    if (intervention.type === 'collect') return 'Nothing ripe to collect here yet.';
    if (intervention.type === 'beaver') return 'A beaver needs water running on from its hex to dam, and a site has only one.';
    if (intervention.type === 'strandline') return 'Nothing new on the strandline: the water brings more by next season.';
    if (intervention.type === 'coppice') return 'Nothing here grows back from the stump: coppice willow, alder, hazel, hawthorn, oak or ash once it has grown stout.';
    if (intervention.type === 'hay_cut') return 'Nothing here to cut for hay.';
    if (intervention.type === 'nest_box') return 'This hex already has its nest box.';
    if (intervention.type === 'cross') return 'Those two cannot be crossed now: both must be in flower, and the mother not yet pollinated by hand.';
    if (intervention.type === 'plant') {
      return seeds.value[intervention.data?.speciesId] ? 'You follow every plant here, so none can make way for the seed.' : 'You have no seeds of that species.';
    }
    return 'This intervention could not be applied there. Choose another hex.';
  }

  /** How many plants of each species a hex holds. */
  function plantsIn(chunkId: string): Record<string, number> {
    const counts: Record<string, number> = {};
    engine.value?.readChunks().get(chunkId)?.species.forEach(({ speciesId }) => { counts[speciesId] = (counts[speciesId] ?? 0) + 1; });
    return counts;
  }

  /** Every plant that comes up is tagged, so no new tag means the seed was not viable. A kind now fewer made way. */
  function plantedMessage(speciesId: string, tagsBefore: number, before: Record<string, number>, after: Record<string, number>): string {
    const name = speciesInfo(speciesId).name;
    const cleared = Object.keys(before).find(id => (after[id] ?? 0) < before[id]);
    return Object.keys(engine.value?.getTags() ?? {}).length > tagsBefore
      ? cleared ? `Cleared a small patch of ${speciesInfo(cleared).name} and planted ${name}.` : `Planted ${name}.`
      : `The ${name} seed did not come up. Seed taken before it is fully ripe often fails.`;
  }

  function crossedMessage(): string {
    const crosses = engine.value?.getCrosses() ?? []
    const cross = crosses[crosses.length - 1]
    if (!cross) return 'Pollinated.'
    const [mother, father] = [cross.motherSpecies, cross.fatherSpecies].map(id => speciesInfo(id).name)
    return `${mother} carries ${mother === father ? `pollen of another ${mother}` : `${father} pollen`}. Collect its seed when it ripens; the notebook will compare its seedlings with your prediction.`
  }

  function taggedMessage(instanceId: string): string {
    const tag = engine.value?.getTags()[instanceId];
    return tag ? `Tagged ${tag.label}, a ${speciesInfo(tag.speciesId).name}. Follow it in the Journal.` : 'Tagged.';
  }

  function executeIntervention(intervention: PlayerIntervention): boolean {
    if (!manager.value || !engine.value) return false;
    const validation = manager.value.validateIntervention(intervention.type, observedTick.value);
    if (!validation.valid) {
      actionMessage.value = validation.reason ?? 'This intervention is not available yet.';
      return false;
    }
    const before = seeds.value;
    const tagsBefore = Object.keys(engine.value.getTags()).length;
    const plantsBefore = plantsIn(intervention.chunkId);
    const success = engine.value.executeIntervention(intervention);
    refreshSeeds();
    if (!success) {
      actionMessage.value = failureMessage(intervention);
      return false;
    }
    manager.value.recordUsage(intervention.type, observedTick.value, intervention.chunkId);
    // An armed tool is put away once used, except Plant while seeds of that kind remain; card actions (collect,
    // cross, tag) leave whatever is armed alone.
    if (intervention.type === selectedIntervention.value && (intervention.type !== 'plant' || !seeds.value[intervention.data?.speciesId])) {
      selectedIntervention.value = null;
    }
    actionMessage.value =
      intervention.type === 'collect' ? collectedMessage(before)
      : intervention.type === 'plant' ? plantedMessage(intervention.data.speciesId, tagsBefore, plantsBefore, plantsIn(intervention.chunkId))
      : intervention.type === 'tag' ? taggedMessage(intervention.data.instanceId)
      : intervention.type === 'sample' ? 'Sampled the soil and water. A tray of the soil will show in two weeks what seed it holds.'
      : intervention.type === 'cross' ? crossedMessage()
      : intervention.type === 'trace' ? 'Charted the course on your map.'
      : intervention.type === 'beaver' ? 'The beaver slips into the water. Watch the dam hold it back, and what it eats on the banks.'
      : intervention.type === 'strandline' ? strandlineMessage(before)
      : intervention.type === 'coppice' ? 'Cut to the stump. Light reaches the ground again; the stools grow back in a few years, and the cut wood lies for fungi and beetles.'
      : intervention.type === 'hay_cut' ? 'Cut for hay and carried off. Cut after the seed has set, the meadow keeps its flowers; the poorer ground suits them better than coarse grass.'
      : intervention.type === 'nest_box' ? 'A nest box is up. Tits and nuthatches nest in holes; where old trees are few, a box serves instead.'
      : `${manager.value.getDefinition(intervention.type)?.name ?? 'Intervention'} applied.`;
    return true;
  }

  function selectIntervention(type: InterventionType | null): void {
    selectedIntervention.value = type;
  }

  function exportState() {
    return { selectedPlantSpecies: selectedPlantSpecies.value, managerState: manager.value?.exportState() };
  }

  /** The pouch itself is saved with the Rust world; this restores cooldowns and the chosen species. */
  function importState(state: any) {
    observedTick.value = engine.value?.getCurrentTick() ?? 0;
    selectedIntervention.value = null;
    actionMessage.value = '';
    if (state?.selectedPlantSpecies) selectedPlantSpecies.value = state.selectedPlantSpecies;
    if (state?.managerState && manager.value) manager.value.importState(state.managerState);
    refreshSeeds();
  }

  function reset() {
    seeds.value = {};
    selectedIntervention.value = null;
    selectedPlantSpecies.value = '';
    selectedPlantOrigin.value = undefined;
    pouchByOrigin.value = {};
    actionMessage.value = '';
  }

  return {
    manager,
    engine,
    seeds,
    pouchByOrigin,
    selectedPlantOrigin,
    selectedIntervention,
    selectedPlantSpecies,
    actionMessage,
    isOnCooldown,
    getRemainingCooldown,
    initialize,
    addSeeds,
    saveSeed,
    carryPouch,
    executeIntervention,
    selectIntervention,
    exportState,
    importState,
    reset,
  };
});
