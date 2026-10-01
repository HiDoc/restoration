/** Short notes over the map, a few at a time, each fading after a few seconds; clicking one may open a panel. */
import { ref } from 'vue'
import type { CodexTab } from '@/game/codex'

export type ToastOpens = CodexTab | 'journal'
export interface Toast { id: number; icon: string; text: string; opens?: ToastOpens }

// A few at a time: a burst of discoveries (e.g. after a Season) shouldn't bury the map.
const MAX_TOASTS = 3
const TOAST_MS = 4500

export function useToasts() {
  const toasts = ref<Toast[]>([])
  let lastId = 0
  function notify(icon: string, text: string, opens?: ToastOpens) {
    const toast = { id: ++lastId, icon, text, opens }
    toasts.value = [...toasts.value, toast].slice(-MAX_TOASTS)
    setTimeout(() => { toasts.value = toasts.value.filter(t => t.id !== toast.id) }, TOAST_MS)
  }
  return { toasts, notify }
}
