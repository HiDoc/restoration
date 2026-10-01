/** The world in figures, for the overview, goals and saves: species, vitality and pollution, and the time of year. */
import type { WorldChunk } from './WorldChunk';
import type { SimulationConfig } from './engineConfig';

const SEASONS = ['spring', 'summer', 'autumn', 'winter'] as const;

export function summarize(
  chunks: ReadonlyMap<string, WorldChunk>,
  time: { tick: number; activeChunks: number; simDays: number; timePerTickMinutes: number; config: SimulationConfig },
) {
  let totalSpecies = 0;
  const uniqueSpecies = new Set<string>();
  let avgVitality = 0;
  let avgPollution = 0;
  chunks.forEach(chunk => {
    totalSpecies += chunk.species.size;
    chunk.species.forEach(instance => uniqueSpecies.add(instance.speciesId));
    avgVitality += chunk.biomeState.vitality;
    avgPollution += chunk.biomeState.pollution;
  });
  avgVitality /= chunks.size;
  avgPollution /= chunks.size;

  const seasonLenDays = time.config.seasonLengthTicks!;
  const seasonIdx = Math.floor((Math.floor(time.simDays) % (seasonLenDays * 4)) / seasonLenDays);
  return {
    currentTick: time.tick,
    activeChunks: time.activeChunks,
    totalChunks: chunks.size,
    totalSpecies,
    uniqueSpecies: uniqueSpecies.size,
    avgVitality,
    avgPollution,
    seasonName: SEASONS[seasonIdx] as string,
    seasonProgress: (time.simDays % seasonLenDays) / seasonLenDays,
    dayFraction: time.simDays - Math.floor(time.simDays),
    simDays: time.simDays,
    timePerTickMinutes: time.timePerTickMinutes,
    updateBudgetMs: time.config.updateBudgetMs ?? null,
    chunksPerTick: time.config.chunksPerTick ?? null,
  };
}
