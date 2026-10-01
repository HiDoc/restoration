/**
 * Reading a saved world: the whole save is checked, and its Rust world built, in isolation, so a rejected save
 * leaves the current world playable. Older saves from before the Rust engine are converted.
 */
import { markRaw } from 'vue';
import { RNGManager } from './SeededRNG';
import { SpeciesRegistry } from './SpeciesRegistry';
import { InterventionManager } from './InterventionManager';
import { RustSimulationRuntime, encodeSimulationState, decodeSimulationState } from './rust/SimulationRuntime';
import { FAUNA, FUNGI, validateConfig } from './engineConfig';

/** A save checked and ready to take over the engine. */
export function readSave(serialized: any) {
  const state = decodeSimulationState(encodeSimulationState(serialized));
  if (state?.schemaVersion !== undefined && state.schemaVersion !== 2) throw new Error(`Unsupported simulation save version: ${state.schemaVersion}`);
  const legacy = state?.schemaVersion === undefined;
  if (!legacy && (state.backend !== 'rust-ecs' || !state.rustState)) throw new Error('Invalid Rust simulation save');
  validateConfig(state?.config);
  const config = { ...state.config, seasonLengthTicks: state.config.seasonLengthTicks ?? 90 };
  const minutes = state.timePerTickMinutes ?? config.timePerTickMinutes ?? 1440;
  if (!Number.isInteger(minutes) || minutes < 1 || minutes > 1440) throw new Error('Invalid saved tick duration');
  const savedDays = state.simTimeDays ?? (state.currentTick ?? 0) * minutes / 1440;
  if (!Number.isFinite(savedDays) || savedDays < 0) throw new Error('Invalid saved simulation time');
  if (legacy) {
    for (const [, chunk] of state.chunks) {
      for (const instance of [...(chunk.species ?? []).map((entry: [string, any]) => entry[1]), ...(chunk.seedBank ?? [])]) {
        const profile = instance.genetics;
        if (profile && !(profile.traits instanceof Map)) {
          // Historical JSON saves serialized native Maps as empty objects.
          profile.traits = new Map(Array.isArray(profile.traits) ? profile.traits : Object.entries(profile.traits ?? {}));
        }
      }
    }
  }

  // Validate the entire Rust save in an isolated instance before touching this
  // engine. A rejected save must leave the current world playable.
  const runtime = markRaw(new RustSimulationRuntime());
  const response = legacy
    ? runtime.request({
      op: 'init', config, tick: state.currentTick ?? 0, simTimeDays: savedDays,
      chunks: state.chunks.map((entry: [string, unknown]) => entry[1]),
      speciesDefinitions: SpeciesRegistry.getInstance().getAllSpecies(), faunaDefinitions: FAUNA, fungusDefinitions: FUNGI
    })
    : runtime.request({ op: 'import', state: state.rustState });
  if (!response.snapshot) throw new Error('Save is missing its simulation snapshot');
  if (!legacy) {
    const coreConfig = state.rustState.config;
    for (const key of ['worldWidth', 'worldHeight', 'masterSeed', 'seasonLengthTicks']) {
      if (coreConfig[key] !== config[key]) throw new Error('Saved settings do not match the Rust simulation');
    }
    if (coreConfig.timePerTickMinutes !== minutes) throw new Error('Saved tick duration does not match the Rust simulation');
  }
  const rng = RNGManager.create(config.masterSeed);
  if (state.rngState) {
    rng.importState(state.rngState);
    if (rng.generateStateHash() !== state.rngState.stateHash) throw new Error('Invalid saved random generator state');
  }
  if (state.eventJournal) {
    const journal = JSON.parse(state.eventJournal);
    if (!Array.isArray(journal.events)) throw new Error('Invalid saved event journal');
  }
  const manager = new InterventionManager();
  if (state.interventionState) manager.importState(state.interventionState);
  if (state.activeChunks !== undefined && !Array.isArray(state.activeChunks)) throw new Error('Invalid saved active chunks');
  const activeChunks = new Set<string>(state.activeChunks ?? []);
  return { runtime, response, config, minutes, rng, manager, activeChunks, eventJournal: state.eventJournal as string | undefined, interventionState: state.interventionState };
}
