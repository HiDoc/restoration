/**
 * The map's memory: a light copy of the hexes every few days, the latest two dozen, so the player can scrub back
 * and see how the land looked.
 */
import { computed, ref, type ComputedRef } from 'vue'
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry'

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
    frames.value.push({ tick, capturedAt: new Date().toISOString(), grid: liveGrid.value.map(copyHex) })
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

function copyHex(chunk: any) {
  const base: any = {
    id: chunk.id,
    x: chunk.x,
    y: chunk.y,
    biomeState: chunk?.biomeState ? { ...chunk.biomeState } : {},
    pollinatorDensity: chunk.pollinatorDensity ?? 0,
    birdsActivity: chunk.birdsActivity ?? 0,
    seedBankCount: chunk.seedBank?.length || 0,
  }
  if (chunk.birds) base.birds = { ...chunk.birds }
  const speciesLabel = speciesLabelOf(chunk)
  if (speciesLabel) base.speciesLabel = speciesLabel
  return base
}

function speciesLabelOf(chunk: any): string | undefined {
  const species: Map<string, any[]> | undefined = chunk.species
  if (!species || species.size === 0) return undefined
  const counts = new Map<string, number>()
  species.forEach((instances, id) => counts.set(id, (counts.get(id) || 0) + (instances?.length || 0)))
  const registry = SpeciesRegistry.getInstance()
  const labels = Array.from(counts.keys()).slice(0, 3).map(id => abbreviate(registry.getSpecies(id)?.name || id))
  return `${labels.join(',')} (${counts.size})`
}

function abbreviate(name: string): string {
  if (!name) return ''
  const parts = name.split(/\s+/).filter(Boolean)
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase()
  return name.replace(/[^a-zA-Z]/g, '').slice(0, 3).toUpperCase()
}
