/** A soil and water sample, as the engine keeps it for a hex. */
export interface Sample {
  tick: number
  ph: number
  moisture: number
  nutrients: number
  pollution: number
  standingWater: number
  /** Species the sample's germination tray brings up; shown once the tray is ready. */
  tray: string[]
  trayReady: number
}

interface Ground { ph?: number; moisture?: number; soil?: number; pollution?: number; standingWater?: number }

export function phClass(ph: number): string {
  return ph < 5 ? 'strongly acid' : ph < 5.8 ? 'acid' : ph < 6.6 ? 'slightly acid' : ph < 7.4 ? 'neutral' : 'alkaline'
}

/** How far a reading may drift before the sample no longer describes the hex. */
const MATERIAL = 0.15

const pct = (value: number) => `${Math.round(value * 100)}%`

/** The sample's readings in words, and whether the hex has changed materially since. */
export function sampleReadings(sample: Sample, now: Ground): { rows: Array<{ label: string; value: string }>; changed: boolean } {
  const drift = [
    Math.abs((now.moisture ?? 0) - sample.moisture),
    Math.abs((now.soil ?? 0) - sample.nutrients),
    Math.abs((now.pollution ?? 0) - sample.pollution),
    Math.abs((now.standingWater ?? 0) - sample.standingWater),
  ]
  return {
    rows: [
      { label: 'Soil pH', value: `${sample.ph.toFixed(1)}, ${phClass(sample.ph)}` },
      { label: 'Moisture', value: pct(sample.moisture) },
      { label: 'Nutrients', value: pct(sample.nutrients) },
      { label: 'Pollution', value: pct(sample.pollution) },
      { label: 'Standing water', value: sample.standingWater > 0.01 ? pct(sample.standingWater) : 'none' },
    ],
    changed: drift.some(d => d > MATERIAL) || Math.abs((now.ph ?? sample.ph) - sample.ph) > 0.3,
  }
}

/** The tray in words: waiting, or what came up. */
export function trayWords(sample: Sample, tick: number, nameOf: (id: string) => string, dayTicks = 1): string {
  if (tick < sample.trayReady) {
    const days = Math.ceil((sample.trayReady - tick) / dayTicks)
    return `Germination tray: ready in ${days} ${days === 1 ? 'day' : 'days'}.`
  }
  return sample.tray.length
    ? `Germination tray: ${sample.tray.map(nameOf).join(', ')} came up.`
    : 'Germination tray: nothing came up; the soil holds no live seed.'
}

interface FlowingHex { id: string; x: number; y: number; bed?: string | null; running?: boolean }

/** The bed water takes from `start`, wet or dry, hex by hex down to where the land is lowest. */
export function bedFrom<T extends FlowingHex>(hexes: Iterable<T>, start: string): T[] {
  const byId = new Map<string, T>()
  for (const hex of hexes) byId.set(hex.id, hex)
  const path: T[] = []
  // Always downhill, so the path cannot loop.
  for (let at = byId.get(start); at; at = at.bed ? byId.get(at.bed) : undefined) path.push(at)
  return path
}

/**
 * A marker released in a hex goes where the water runs: down its bed, until it reaches ground too dry to shed
 * water on, where it soaks in. The engine carries floating seed the same way.
 */
export function traceWater<T extends FlowingHex>(hexes: Iterable<T>, start: string): T[] {
  const bed = bedFrom(hexes, start)
  const stop = bed.findIndex(hex => !hex.running)
  return stop === -1 ? bed : bed.slice(0, stop + 1)
}

/** Where the marker went, in words. */
export function traceWords(path: Array<{ x: number; y: number }>): string {
  const at = (hex: { x: number; y: number }) => `(${hex.x}, ${hex.y})`
  if (path.length < 2) return 'The marker stays put: water here is not running anywhere.'
  return `The marker runs from ${at(path[0])} to ${path.slice(1).map(at).join(', then ')}, where the water stops.`
}
