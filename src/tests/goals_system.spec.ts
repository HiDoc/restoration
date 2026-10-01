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

  it('are done whenever the world meets them, once, and the player can choose which to work on', () => {
    const engine = world();
    const store = useGoalsStore();
    const pouch = useInterventionStore();
    store.initialize(engine, 'meadow');
    pouch.initialize(engine);
    expect(store.current?.id).toBe('listen_1');
    // Sampling before listening still counts: the goal waiting on it is done, the current one stays.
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

  it('keep what was done across save and load, and read a save from before the lesson plan', () => {
    const engine = world();
    const store = useGoalsStore();
    store.initialize(engine, 'meadow');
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
