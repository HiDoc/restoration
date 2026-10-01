/**
 * The welcome, the pointer that shows which control the current goal needs, and which lessons the player has
 * already been told (each "What you learned" is told once, on whichever site). Kept per player, not per save.
 */
import { defineStore } from 'pinia'
import { ref } from 'vue'

const STORAGE_KEY = 'ecosim-tutorial-state'

export const useTutorialStore = defineStore('tutorial', () => {
  const hasSeenWelcome = ref(false)
  const showWelcomeModal = ref(false)
  /** Pointers on, unless the player chose to play without them. */
  const enabled = ref(true)
  const learned = ref(new Set<string>())

  function save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(exportState()))
    } catch {}
  }

  function initializeTutorial() {
    try {
      importState(JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null'))
    } catch {}
    showWelcomeModal.value = !hasSeenWelcome.value
  }

  function welcomed(pointers: boolean) {
    showWelcomeModal.value = false
    hasSeenWelcome.value = true
    enabled.value = pointers
    save()
  }
  const startTutorial = () => welcomed(true)
  const skipTutorial = () => welcomed(false)
  const dismissWelcome = () => welcomed(enabled.value)

  function setPointers(on: boolean) {
    enabled.value = on
    save()
  }

  function markLearned(id: string) {
    learned.value.add(id)
    save()
  }

  function exportState() {
    return { hasSeenWelcome: hasSeenWelcome.value, enabled: enabled.value, learned: [...learned.value] }
  }
  function importState(state: Partial<ReturnType<typeof exportState>> | null | undefined) {
    if (!state) return
    hasSeenWelcome.value = state.hasSeenWelcome ?? hasSeenWelcome.value
    enabled.value = state.enabled ?? enabled.value
    learned.value = new Set(state.learned ?? [])
  }

  return { hasSeenWelcome, showWelcomeModal, enabled, learned, initializeTutorial, startTutorial, skipTutorial, dismissWelcome, setPointers, markLearned, exportState, importState }
})
