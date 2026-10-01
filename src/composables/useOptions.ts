/** The player's display and play settings, kept in the browser between sessions, and the view they last chose. */
import { reactive, ref, watch } from 'vue'
import type { VizMode } from '@/components/simulation/types'

const OPTIONS_KEY = 'simOptionsV1'
const VIEW_KEY = 'ecosim-view-mode'
/** Milliseconds per simulated day, from fast to slow. */
const SPEEDS = [10, 50, 100, 200, 500, 1000]

export type ViewMode = 'contemplative' | 'analytical'

export function useOptions() {
  const options = reactive({
    worldWidth: 6,
    worldHeight: 6,
    tickMs: 100,
    vizMode: 'rgb' as VizMode,
    showLabels: true,
    autoSave: false,
  })
  const viewMode = ref<ViewMode>('analytical')

  /** Settings from a save or the browser, each taken only if it is a sensible value. */
  function applySaved(saved: Partial<typeof options> | null) {
    if (!saved || typeof saved !== 'object') return
    for (const dimension of ['worldWidth', 'worldHeight'] as const) {
      const value = Number(saved[dimension])
      if (Number.isInteger(value) && value >= 1 && value <= 20) options[dimension] = value
    }
    const tickMs = Number(saved.tickMs)
    if (Number.isFinite(tickMs)) options.tickMs = Math.max(10, Math.min(1000, tickMs))
    if (typeof saved.showLabels === 'boolean') options.showLabels = saved.showLabels
    if (typeof saved.autoSave === 'boolean') options.autoSave = saved.autoSave
  }

  function load() {
    try {
      const raw = localStorage.getItem(OPTIONS_KEY)
      if (raw) applySaved(JSON.parse(raw))
      const view = localStorage.getItem(VIEW_KEY)
      if (view === 'contemplative' || view === 'analytical') viewMode.value = view
    } catch {}
  }

  function toggleView() {
    viewMode.value = viewMode.value === 'contemplative' ? 'analytical' : 'contemplative'
    try {
      localStorage.setItem(VIEW_KEY, viewMode.value)
    } catch {}
  }

  const faster = () => { options.tickMs = [...SPEEDS].reverse().find(speed => speed < options.tickMs) ?? SPEEDS[0] }
  const slower = () => { options.tickMs = SPEEDS.find(speed => speed > options.tickMs) ?? SPEEDS[SPEEDS.length - 1] }

  watch(options, value => {
    try {
      localStorage.setItem(OPTIONS_KEY, JSON.stringify(value))
    } catch {}
  }, { deep: true })

  return { options, viewMode, applySaved, load, toggleView, faster, slower }
}
