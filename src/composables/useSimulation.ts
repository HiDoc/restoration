/**
 * The running world: the engine, the loop that ticks it, and what the screen reads from it after each tick
 * (statistics, the calendar, the hexes). The engine is not reactive; `viewVersion` tells the view it changed.
 */
import { computed, reactive, ref, shallowRef } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import { FixedStepLoop } from '@/core/FixedStepLoop'

const SEASONS = ['spring', 'summer', 'autumn', 'winter']

export function useSimulation(view: {
  stepMs: number
  /** Time may not move on (an emptied land to acknowledge). */
  halted: () => boolean
  /** After the frame's last tick: bring goals, knowledge and history up to date. */
  refresh: () => void
  /** After each statistics read. */
  measured: (sim: SimulationEngine) => void
}) {
  const engine = shallowRef<SimulationEngine | null>(null)
  const isInitializing = ref(true)
  const runtimeError = ref<string | null>(null)
  const isRunning = ref(false)
  const width = ref(6)
  const height = ref(6)
  const stats = reactive({ seasonName: 'spring', simDays: 0, currentTick: 0, activeChunks: 0, totalSpecies: 0, avgVitality: 0, avgPollution: 0 })
  const currentYear = ref(0)
  const yearProgress = ref(0)
  const viewVersion = ref(0)

  // The loop may run several ticks in one frame; the view catches up once, after the frame's last tick.
  let refreshQueued = false
  const loop = new FixedStepLoop(() => {
    if (!engine.value || runtimeError.value) return
    // Rust owns the full ecology schedule. Vue only observes the completed tick.
    engine.value.update()
    if (refreshQueued) return
    refreshQueued = true
    queueMicrotask(() => {
      refreshQueued = false
      view.refresh()
    })
  }, {
    stepMs: view.stepMs,
    maxCatchUpSteps: 5,
    onError(error) {
      isRunning.value = false
      runtimeError.value = error instanceof Error ? error.message : String(error)
      console.error('Simulation update failed:', error)
    },
  })

  const chunkGrid = computed(() => {
    void viewVersion.value
    if (!engine.value) return [] as any[]
    // The engine refreshes its chunks in place; a fresh view of each (reading through to the chunk) tells the
    // map tiles they changed.
    return Array.from(engine.value.readChunks().values())
      .filter(chunk => chunk.x < width.value && chunk.y < height.value)
      .sort((a, b) => a.y - b.y || a.x - b.x)
      .map(chunk => Object.create(chunk))
  })

  function updateStats() {
    const sim = engine.value
    if (!sim) return
    viewVersion.value++
    const s = sim.getStatistics()
    Object.assign(stats, {
      seasonName: s.seasonName,
      simDays: s.simDays ?? 0,
      currentTick: s.currentTick,
      activeChunks: s.activeChunks,
      totalSpecies: s.totalSpecies,
      avgVitality: s.avgVitality,
      avgPollution: s.avgPollution,
    })
    currentYear.value = sim.getCurrentYear()
    yearProgress.value = sim.getYearProgress()
    view.measured(sim)
  }

  const canRun = () => !!engine.value && !isInitializing.value && !view.halted() && !runtimeError.value
  function start() {
    if (!canRun()) return
    loop.start()
    isRunning.value = true
  }
  function pause() {
    loop.pause()
    isRunning.value = false
  }
  function stepOnce() {
    if (canRun()) loop.step()
  }
  const toggleRunState = () => (isRunning.value ? pause() : start())

  const seasonIndex = computed(() => Math.max(0, SEASONS.indexOf(stats.seasonName.toLowerCase())))
  const seasonLabel = computed(() => stats.seasonName.charAt(0).toUpperCase() + stats.seasonName.slice(1))
  const simDays = computed(() => Math.floor(stats.simDays ?? stats.currentTick))

  return {
    engine, isInitializing, runtimeError, isRunning, width, height, stats, currentYear, yearProgress, viewVersion, loop,
    chunkGrid, updateStats, start, pause, stepOnce, toggleRunState, seasonIndex, seasonLabel, simDays,
  }
}
