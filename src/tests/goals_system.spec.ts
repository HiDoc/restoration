import { beforeEach, describe, expect, it } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { GOALS, goalsFor } from '@/simulation/GoalsSystem';
import { SimulationEngine } from '@/simulation/SimulationEngine';
import { useGoalsStore } from '@/stores/goalsStore';
import { useInterventionStore } from '@/stores/interventionStore';

function world() {
  return new SimulationEngine({
    worldWidth: 3, worldHeight: 3, chunkSize: 32,
    tickRate: 10, masterSeed: 4321, maxActiveChunks: 9,
  });
}


describe('goals that teach', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('open with lessons, each saying what to do, where, and what it shows', () => {
    const lessons = GOALS.filter(goal => goal.lesson);
    expect(GOALS.slice(0, lessons.length)).toEqual(lessons);
    expect(lessons.map(goal => goal.id)).toEqual([
      'listen_1', 'sample_1', 'planted_1', 'interactions_1', 'collect_1', 'own_seed_1', 'trace_1', 'beaver_1', 'strandline_1', 'cross_1', 'seedling_1',
    ]);
    for (const { lesson } of lessons) {
      expect(lesson!.do.length).toBeLessThan(120);
      expect(lesson!.pointAt.length).toBeGreaterThan(0);
      expect(lesson!.learned.length).toBeGreaterThan(40);
    }
    expect(new Set(GOALS.map(goal => goal.id)).size).toBe(GOALS.length);
  });

  it('begin the chalk pit with its soil', () => {
    expect(goalsFor('chalk')[0].id).toBe('sample_1');
    expect(goalsFor('meadow')[0].id).toBe('listen_1');
    // Rain sinks into chalk: no strandline to search there.
    expect(goalsFor('chalk').map(goal => goal.id)).not.toContain('strandline_1');
    expect(goalsFor('chalk').map(goal => goal.id)).not.toContain('beaver_1');
    expect(goalsFor('chalk')).toHaveLength(GOALS.length - 2);
  });

  it('are done once offered, one at a time, and the player can choose which to work on', () => {
    const engine = world();
    const store = useGoalsStore();
    const pouch = useInterventionStore();
    store.initialize(engine, 'meadow');
    pouch.initialize(engine);
    expect(store.current?.id).toBe('listen_1');
    // Sampling before listening still counts: the offered goal waiting on it is done, the current one stays.
    pouch.executeIntervention({ chunkId: 'chunk_1_1', type: 'sample', x: 0.5, y: 0.5, data: {} });
    expect(store.evaluate(1).map(goal => goal.id)).toEqual(['sample_1']);
    expect(store.evaluate(2)).toEqual([]);
    expect(store.current?.id).toBe('listen_1');
    store.note('listen');
    expect(store.evaluate(3).map(goal => goal.id)).toEqual(['listen_1']);
    expect(store.current?.id).toBe('planted_1');
    store.focus('trace_1');
    expect(store.current?.id).toBe('trace_1');
    expect(store.later[0].id).toBe('planted_1');
  });

  it('come one per check when several are met together, offered goals first', () => {
    const engine = world();
    const store = useGoalsStore();
    store.initialize(engine, 'meadow');
    // Tracing water is a later lesson, not yet offered; listening is the current one.
    store.note('trace');
    store.note('listen');
    expect(store.evaluate(1).map(goal => goal.id)).toEqual(['listen_1']);
    // With no offered goal ready, a goal met before its turn comes next rather than waiting.
    expect(store.evaluate(2).map(goal => goal.id)).toEqual(['trace_1']);
    expect(store.evaluate(3)).toEqual([]);
  });

  it('follow a plant through its cycle: seed, seedlings, a year, a second generation', () => {
    const tag = (reason: string, extra: object = {}) => ({ label: '', speciesId: 'red_fescue', taggedTick: 0, reason, seedsSet: 0, descendants: 0, ...extra });
    const at = (tick: number, tagged: object[]) => ({
      getTags: () => Object.fromEntries(tagged.map((t, i) => [`p${i}`, t])),
      getConfig: () => ({ timePerTickMinutes: 1440 }),
      getCurrentTick: () => tick,
    }) as unknown as SimulationEngine;
    const value = (id: string, engine: SimulationEngine) => GOALS.find(goal => goal.id === id)!.evaluator(engine, {} as any, {});
    const young = at(100, [tag('planted', { seedsSet: 2 }), tag('crossed'), tag('chosen', { descendants: 1 })]);
    expect([value('seeds_set_1', young), value('descendants_1', young), value('year_1', young), value('crossed_seed_1', young)]).toEqual([1, 1, 0, 0]);
    const older = at(400, [tag('planted'), tag('planted', { died: { tick: 300, cause: 'drought', ageDays: 300 } }), tag('hybrid', { seedsSet: 1 })]);
    expect([value('year_1', older), value('crossed_seed_1', older)]).toEqual([1, 1]);
  });

  it('keep what was done across save and load, and read a save from before the lesson plan', () => {
    const engine = world();
    const store = useGoalsStore();
    store.initialize(engine, 'meadow');
    store.focus('trace_1');
    store.note('trace');
    store.evaluate(5);
    store.focus('cross_1');
    const saved = JSON.parse(JSON.stringify(store.exportState()));
    store.initialize(engine, 'meadow');
    store.importState(saved);
    expect(store.completed).toEqual({ trace_1: 5 });
    expect(store.current?.id).toBe('cross_1');
    expect(store.actions).toEqual({ trace: 1 });
    // An old save lists the chains' completed goals; those still in the plan stay done.
    store.initialize(engine, 'meadow');
    store.importState({ activeGoalIds: ['sample_5'], systemState: { completedGoals: ['sample_1', 'diversity_5'] } });
    expect(Object.keys(store.completed)).toEqual(['sample_1']);
  });

  it('refreshes intervention cooldowns from authoritative ticks and restores them on load', () => {
    const engine = world();
    const store = useInterventionStore();
    store.initialize(engine);
    expect(store.executeIntervention({ chunkId: 'chunk_1_1', type: 'irrigate', x: 0.5, y: 0.5, data: {} })).toBe(true);
    const cooldown = store.getRemainingCooldown('irrigate');
    expect(cooldown).toBeGreaterThan(0);
    const saved = JSON.parse(JSON.stringify(store.exportState()));
    engine.update();
    expect(store.getRemainingCooldown('irrigate')).toBe(cooldown - 1);
    store.initialize(engine);
    store.importState(saved);
    expect(store.getRemainingCooldown('irrigate')).toBe(cooldown - 1);
  });
});
