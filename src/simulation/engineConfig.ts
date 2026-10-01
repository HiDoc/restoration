/** The engine's settings, the player's interventions, and the catalogue's animals and fungi the engine is given. */
import catalogue from '../database/catalogue.json';
import { buildFungusDefinitions } from './fungusDefinitions';
import { buildFaunaDefinitions } from './faunaDefinitions';
import type { InterventionType } from './InterventionManager';

// Animals come from the same catalogue as the plants.
export const FAUNA = buildFaunaDefinitions(catalogue);
export const FUNGI = buildFungusDefinitions(catalogue as any);

export interface SimulationConfig {
  worldWidth: number;      // Number of chunks horizontally
  worldHeight: number;     // Number of chunks vertically
  chunkSize: number;       // Size of each chunk in game units
  tickRate: number;        // Ticks per second
  masterSeed: number;      // Seed for deterministic simulation
  maxActiveChunks: number; // Observation/viewport selection limit; all chunks evolve
  seasonLengthTicks?: number; // Ticks per season (quarter year)
  // Time scale: minutes of simulated time per engine tick (default 1440 = 1 day)
  timePerTickMinutes?: number;
  /** The restoration site this world is; the engine records it on the seed plants set. */
  site?: string;
  // Legacy diagnostics settings. They never skip ecological updates in Rust.
  updateBudgetMs?: number;
  chunksPerTick?: number;
}

export interface PlayerIntervention {
  chunkId: string;
  x: number;
  y: number;
  type: InterventionType;
  data: any;
  playerId?: string;
  /** Omit to apply now; future ticks are replayable scheduled commands. */
  tick?: number;
}

/** Settings a world can run with: a bounded map and finite, positive time and size. */
export function validateConfig(config: SimulationConfig): void {
  if (!config || !Number.isInteger(config.worldWidth) || !Number.isInteger(config.worldHeight) || config.worldWidth < 1 || config.worldHeight < 1 || config.worldWidth * config.worldHeight > 65536) {
    throw new Error('Simulation world dimensions must be positive integers with at most 65536 chunks');
  }
  for (const value of [config.tickRate, config.chunkSize, config.timePerTickMinutes ?? 1440, config.seasonLengthTicks ?? 90]) {
    if (!Number.isFinite(value) || value <= 0) throw new Error('Simulation time and size settings must be finite and positive');
  }
  const minutes = config.timePerTickMinutes ?? 1440;
  if (!Number.isInteger(minutes) || minutes > 1440) throw new Error('Tick duration must be an integer from 1 to 1440 minutes');
  if (!Number.isInteger(config.seasonLengthTicks ?? 90) || (config.seasonLengthTicks ?? 90) > 100000) throw new Error('Season length must be an integer from 1 to 100000 days');
  if (!Number.isFinite(config.masterSeed)) throw new Error('Simulation seed must be finite');
}
