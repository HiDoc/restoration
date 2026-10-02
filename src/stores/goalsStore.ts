/**
 * The site's goals: which are done, which one the player is working on, and what the player has done here that
 * the engine does not record. Saved with the site.
 */
import { defineStore } from 'pinia';
import { computed, ref, shallowRef } from 'vue';
import { GOALS, goalsFor, progressOf, type Goal } from '@/simulation/GoalsSystem';
import type { SimulationEngine } from '@/simulation/SimulationEngine';
import type { KnowledgeSummary } from '@/game/codex';

const NO_KNOWLEDGE = (): KnowledgeSummary => ({ knownSpecies: 0, completeEntries: 0, interactions: 0, noted: 0 });
const known = (id: string) => GOALS.some(goal => goal.id === id);
/** Later goals shown beside the current one; these and the current goal are done before any other. */
export const LATER_SHOWN = 4;

export const useGoalsStore = defineStore('goals', () => {
  const engine = shallowRef<SimulationEngine | null>(null);
  let knowledge = NO_KNOWLEDGE;
  const site = ref('meadow');
  /** Done goals, by the tick they were done. */
  const completed = ref<Record<string, number>>({});
  /** Each open goal's latest value, for its progress. */
  const values = ref<Record<string, number>>({});
  const actions = ref<Record<string, number>>({});
  /** The goal the player chose to work on, if not the first open one. */
  const focusId = ref<string | null>(null);

  const open = computed(() => goalsFor(site.value).filter(goal => !(goal.id in completed.value)));
  const current = computed<Goal | null>(() => open.value.find(goal => goal.id === focusId.value) ?? open.value[0] ?? null);
  const later = computed(() => open.value.filter(goal => goal !== current.value));
  const offered = computed(() => [current.value, ...later.value.slice(0, LATER_SHOWN)].filter((goal): goal is Goal => !!goal));
  const doneCount = computed(() => Object.keys(completed.value).length);

  function initialize(sim: SimulationEngine, siteId: string, summary: () => KnowledgeSummary = NO_KNOWLEDGE) {
    engine.value = sim;
    knowledge = summary;
    site.value = siteId;
    completed.value = {};
    values.value = {};
    actions.value = {};
    focusId.value = null;
  }

  /**
   * Read every open goal's progress; complete at most one goal per check, so goals met together are told one at
   * a time rather than in a burst. Offered goals go first, the current one before the rest; a goal met before it
   * is offered comes when none of them is ready, so slow offered goals never hold back the others.
   */
  function evaluate(tick: number): Goal[] {
    if (!engine.value) return [];
    const summary = knowledge();
    for (const goal of open.value) values.value[goal.id] = goal.evaluator(engine.value, summary, actions.value);
    const met = (goal: Goal) => progressOf(goal, values.value[goal.id]) >= 1;
    const done = offered.value.find(met) ?? open.value.find(met);
    if (!done) return [];
    completed.value[done.id] = tick;
    return [done];
  }

  /** The player did something the engine does not record. */
  function note(action: string) {
    actions.value[action] = (actions.value[action] ?? 0) + 1;
  }

  function focus(id: string | null) {
    focusId.value = id;
  }

  function exportState() {
    return { site: site.value, completed: completed.value, actions: actions.value, focus: focusId.value };
  }

  /** A save from before the lesson plan keeps the goals it finished that still exist. */
  function importState(state: any) {
    const done: Record<string, number> = state?.completed
      ?? Object.fromEntries((state?.systemState?.completedGoals ?? []).map((id: string) => [id, 0]));
    completed.value = Object.fromEntries(Object.entries(done).filter(([id]) => known(id)));
    actions.value = { ...(state?.actions ?? {}) };
    focusId.value = state?.focus && known(state.focus) ? state.focus : null;
    values.value = {};
  }

  return { site, completed, values, actions, focusId, current, later, doneCount, initialize, evaluate, note, focus, exportState, importState };
});
