/**
 * The goals, in the order they teach the game. The first are lessons, each about one thing the player can do:
 * what to do, which control does it, and what it shows about the land once done. Deeper goals follow, some
 * waiting on a plant's own cycle (its seed, its seedlings, its first year). The player works on one at a time
 * (the first unfinished, or one they choose); goals are done one at a time, offered ones first (see the goals
 * store), so a goal that waits on a season never blocks the rest.
 */
import type { SimulationEngine } from './SimulationEngine';
import type { KnowledgeSummary } from '@/game/codex';
import { speciesInfo } from '@/game/speciesInfo';

/** What the player has done on this site that the engine does not record: listen, trace, collect. */
export type Actions = Readonly<Record<string, number>>;

export interface Lesson {
  /** What to do, in a sentence. */
  do: string;
  /** Selectors of the controls to point at; the first on screen is used. */
  pointAt: string[];
  /** What doing it shows about the land, told once the goal is done. */
  learned: string;
}

export interface Goal {
  id: string;
  title: string;
  description: string;
  targetValue: number;
  evaluator: (engine: SimulationEngine, knowledge: KnowledgeSummary, actions: Actions) => number;
  lesson?: Lesson;
}

const tags = (engine: SimulationEngine) => Object.values(engine.getTags());
const planted = (engine: SimulationEngine) => tags(engine).filter(tag => tag.reason === 'planted');
const crossed = (engine: SimulationEngine) => tags(engine).filter(tag => tag.reason === 'hybrid' || tag.reason === 'crossed');
/** Plants you sowed still alive a year after they came up. */
const yearOld = (engine: SimulationEngine) => {
  const dayTicks = 1440 / (engine.getConfig().timePerTickMinutes ?? 1440);
  return planted(engine).filter(tag => !tag.died && engine.getCurrentTick() - tag.taggedTick >= 365 * dayTicks).length;
};
const sampled = (engine: SimulationEngine) => [...engine.readChunks().values()].filter(chunk => (chunk as any).sample).length;
const animalKinds = (engine: SimulationEngine, bird: boolean) => {
  const kinds = new Set<string>();
  for (const chunk of engine.readChunks().values()) {
    for (const [id, count] of Object.entries(((chunk as any).fauna ?? {}) as Record<string, number>)) {
      if (count >= 1 && (speciesInfo(id).kind === 'bird') === bird) kinds.add(id);
    }
  }
  return kinds.size;
};

const MAP = '.chunk-grid-container';
const lesson = (id: string, title: string, target: number, evaluator: Goal['evaluator'], lesson: Lesson): Goal => ({
  id, title, description: lesson.do, targetValue: target, evaluator, lesson,
});
const goal = (id: string, title: string, description: string, target: number, evaluator: Goal['evaluator']): Goal => ({
  id, title, description, targetValue: target, evaluator,
});

export const GOALS: Goal[] = [
  lesson('listen_1', 'Listen', 1, (_, __, a) => a.listen ?? 0, {
    do: 'Open a hex and choose Listen.',
    pointAt: ['[data-action="listen"]', MAP],
    learned: 'Animals are heard before they are seen. A song tells you who lives here and roughly where; the Codex keeps what you heard until you see it.',
  }),
  lesson('sample_1', 'First Sample', 1, sampled, {
    do: 'Open a hex and choose Sample.',
    pointAt: ['[data-action="sample"]', MAP],
    learned: 'The sample reads the soil’s pH and moisture, and its tray shows in two weeks what seed lies buried there. pH decides much of what can grow: few plants thrive on both acid ground and lime.',
  }),
  lesson('planted_1', 'First Sowing', 1, engine => planted(engine).length, {
    do: 'Choose Plant, then a hex: sow where the card says the seed likes it.',
    pointAt: ['[data-action="plant"]', '[data-intervention="plant"]'],
    learned: 'Each plant has its own range of moisture, light and soil pH. Sown where they fit, seeds come up and grow; outside it they sicken, and the Journal says why.',
  }),
  lesson('interactions_1', 'A Visit Witnessed', 1, (_, k) => k.interactions, {
    do: 'When insects come, open their hex, find them under Animals and use ⋯ to photograph or follow one.',
    pointAt: ['[data-row-menu="animal"]', '[data-tab="animals"]', MAP],
    learned: 'Each visit links an animal to a plant: whose nectar it drinks, whose pollen it carries, whose leaves its caterpillars eat. The Codex builds the web from what you witness.',
  }),
  lesson('collect_1', 'Seed Saver', 1, (_, __, a) => a.collect ?? 0, {
    do: 'When plants are in fruit, open their hex and choose Collect.',
    pointAt: ['[data-action="collect"]', MAP],
    learned: 'Ripe seed is dark and dry; seed taken early often fails to come up. Seed saved here carries the traits of plants that have survived here.',
  }),
  lesson('own_seed_1', 'Home-grown', 1, engine => planted(engine).filter(tag => tag.origin).length, {
    do: 'Sow seed you collected: the pouch lists it with the place it came from.',
    pointAt: ['#nv-plant-species', '[data-intervention="plant"]'],
    learned: 'Plants from local seed suit the place: over generations a population shifts towards what survives it. The Journal’s common gardens compare seed of different origins side by side.',
  }),
  lesson('trace_1', 'Where the Water Goes', 1, (_, __, a) => a.trace ?? 0, {
    do: 'Open a hex and choose Trace.',
    pointAt: ['[data-action="trace"]', MAP],
    learned: 'Water runs downhill from hex to hex and gathers where the ground is lowest. Where it stops the ground stays wet longest; the slopes above it dry first.',
  }),
  lesson('beaver_1', 'Keystone', 1, engine => Number([...engine.readChunks().values()].some(chunk => (chunk as any).beaver)), {
    do: 'Release the beaver where a course runs past willow, birch or hazel: open that hex and choose Beaver.',
    pointAt: ['[data-action="beaver"]', '[data-action="trace"]', MAP],
    learned: 'A beaver is a keystone species: one animal that remakes the land. Its dam holds water into a pond and wet ground; it fells trees for bark, letting light in, and willow and hazel grow back thicker. Where it settles decides what can grow.',
  }),
  lesson('strandline_1', 'Strandline', 1, (_, __, a) => a.strandline ?? 0, {
    do: 'Follow a charted course to where it ends and choose Strandline: search what the water left.',
    pointAt: ['[data-action="strandline"]', '[data-action="trace"]', MAP],
    learned: 'Water sorts what it carries and drops it where it slows: a line of seed, twigs and leaves. Plants of wet ground spread this way, downstream from hex to hex; a stream also brings seed from beyond the site.',
  }),
  lesson('cross_1', 'Pollen Carrier', 1, engine => engine.getCrosses().length, {
    do: 'Open a hex with plants in flower and choose Cross: pollen from one, seed on another.',
    pointAt: ['[data-action="cross"]', MAP],
    learned: 'Pollen fertilises plants of its own species or genus. The seedlings mix their parents’ traits, and some fall outside both: your prediction is tested in the notebook.',
  }),
  lesson('seedling_1', 'New Blood', 1, engine => crossed(engine).length, {
    do: 'Collect the seed of your cross when it is ripe and sow it, or let it fall and come up.',
    pointAt: ['[data-action="collect"]', MAP],
    learned: 'A crossed seedling is new: it may be stronger than its parents, weaker, or suited to ground neither could hold. The land decides which of your plants go on.',
  }),
  goal('planted_3', 'Green Fingers', 'Plant 3 seeds that come up', 3, engine => planted(engine).length),
  goal('tagged_3', 'Following Lives', 'Follow 3 plants in your Journal', 3, engine => tags(engine).length),
  // A plant's own cycle: seed, seedlings, a year, a second generation.
  goal('seeds_set_1', 'Full Circle', 'A plant you sowed sets seed', 1, engine => planted(engine).filter(tag => tag.seedsSet > 0).length),
  goal('descendants_1', 'Next Generation', 'A plant you follow has a seedling', 1, engine => tags(engine).filter(tag => tag.descendants > 0).length),
  goal('sample_5', 'Soil Surveyor', 'Sample 5 hexes', 5, sampled),
  goal('year_1', 'A Year On', 'A plant you sowed is alive a year after it came up', 1, yearOld),
  goal('interactions_10', 'Web Watcher', 'Witness 10 plant–animal interactions', 10, (_, k) => k.interactions),
  goal('noted_5', 'Phenologist', 'Note 5 firsts in your calendar', 5, (_, k) => k.noted),
  goal('kinds_12', 'Growing Diversity', 'Grow 12 kinds of plant', 12, engine => engine.getStatistics().uniqueSpecies),
  goal('pollinators_3', 'Buzzing', 'Have 3 kinds of pollinator visiting at once', 3, engine => animalKinds(engine, false)),
  goal('birds_3', 'Birdsong', 'Have 3 kinds of bird living here at once', 3, engine => animalKinds(engine, true)),
  goal('crossed_seed_1', 'Second Generation', 'A seedling of your cross sets seed of its own', 1, engine => crossed(engine).filter(tag => tag.seedsSet > 0).length),
  goal('interactions_25', 'Naturalist', 'Witness 25 interactions', 25, (_, k) => k.interactions),
  goal('complete_3', 'Deep Understanding', 'Complete 3 Codex entries (every fact and partner seen)', 3, (_, k) => k.completeEntries),
  goal('kinds_18', 'Biodiversity Haven', 'Grow 18 kinds of plant', 18, engine => engine.getStatistics().uniqueSpecies),
  goal('health_70', 'Flourishing', 'Raise average vitality to 70%', 0.7, engine => engine.getStatistics().avgVitality),
];

// A site whose lesson is its soil begins with the sample.
const FIRST: Record<string, string> = { chalk: 'sample_1' };
// Lessons a site cannot teach: rain sinks into chalk, so no water carries seed or holds a beaver there.
const UNTAUGHT: Record<string, string[]> = { chalk: ['strandline_1', 'beaver_1'] };

/** The goals in the order a site teaches them. */
export function goalsFor(site: string): Goal[] {
  const taught = GOALS.filter(goal => !UNTAUGHT[site]?.includes(goal.id));
  const first = taught.find(goal => goal.id === FIRST[site]);
  return first ? [first, ...taught.filter(goal => goal !== first)] : taught;
}

/** How far the world is towards a goal, 0 to 1. */
export function progressOf(goal: Goal, value: number): number {
  return Math.min(1, value / goal.targetValue);
}
