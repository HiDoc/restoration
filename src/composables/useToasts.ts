/** Short notes over the map, a few at a time, each fading after a few seconds; clicking one may open a panel. */
import { ref } from 'vue'
import type { CodexTab } from '@/game/codex'

export type ToastOpens = CodexTab | 'journal'
export interface Toast { id: number; icon: string; text: string; opens?: ToastOpens; reward?: boolean }

// A few at a time: a burst of discoveries (e.g. after a Season) shouldn't bury the map.
const MAX_TOASTS = 3
const TOAST_MS = 4500

export function useToasts() {
  const toasts = ref<Toast[]>([])
  let lastId = 0
  function show(toast: Omit<Toast, 'id'>) {
    const shown = [...toasts.value, { ...toast, id: ++lastId }]
    // Over the limit, the oldest note goes first, but a reward only makes way for another reward.
    while (shown.length > MAX_TOASTS) {
      const note = shown.findIndex(t => !t.reward)
      shown.splice(note < 0 ? 0 : note, 1)
    }
    toasts.value = shown
    const id = lastId
    setTimeout(() => { toasts.value = toasts.value.filter(t => t.id !== id) }, TOAST_MS)
  }
  const notify = (icon: string, text: string, opens?: ToastOpens) => show({ icon, text, opens })
  /** Goals done, stages reached, seed sent: a burst of discoveries must not push these out. */
  const reward = (icon: string, text: string) => show({ icon, text, reward: true })
  return { toasts, notify, reward }
}
