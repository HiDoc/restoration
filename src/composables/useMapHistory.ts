/**
 * The map's memory: a light copy of the hexes every few days, the latest two dozen, so the player can scrub back
 * and see how the land looked.
 */
import { computed, markRaw, ref, type ComputedRef } from 'vue'

type Frame = { tick: number; capturedAt: string; grid: any[] }
/** Days between frames, and frames kept. */
export const HISTORY = { captureEvery: 12, maxFrames: 24 }

export function useMapHistory(liveGrid: ComputedRef<any[]>) {
  const frames = ref<Frame[]>([])
  /** The frame on show, or -1 for the live map. */
  const shown = ref(-1)
  const grid = computed(() => (shown.value === -1 ? liveGrid.value : frames.value[shown.value]?.grid || liveGrid.value))

  function capture(tick: number) {
    const viewingLatest = shown.value !== -1 && shown.value === frames.value.length - 1
    frames.value.push({ tick, capturedAt: new Date().toISOString(), grid: markRaw(liveGrid.value.map(copyHex)) })
    if (frames.value.length > HISTORY.maxFrames) {
      frames.value.shift()
      if (shown.value !== -1) shown.value = Math.max(0, shown.value - 1)
    }
    if (shown.value !== -1) shown.value = viewingLatest ? frames.value.length - 1 : Math.min(shown.value, frames.value.length - 1)
  }

  function scrub(index: number) {
    shown.value = Math.max(-1, Math.min(frames.value.length - 1, index))
  }

  function clear() {
    frames.value = []
    shown.value = -1
  }

  return { frames, shown, grid, capture, scrub, clear }
}

/** What the map draws of a hex. The engine changes its hexes in place, so the plants are copied. */
function copyHex(chunk: any) {
  const species: unknown[] = []
  chunk.species?.forEach(({ speciesId, phenologyStage, reproductiveOutput, limit }: any) => species.push({ speciesId, phenologyStage, reproductiveOutput, limit }))
  return {
    id: chunk.id,
    x: chunk.x,
    y: chunk.y,
    biomeState: { ...chunk.biomeState },
    pollinatorDensity: chunk.pollinatorDensity ?? 0,
    species,
    fauna: { ...chunk.fauna },
  }
}
