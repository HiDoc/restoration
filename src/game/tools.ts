/**
 * The actions a stage of restoration opens: a warden's ways of holding succession back. Once a site has reached
 * the stage, the player has them on every site.
 */
import { STAGES } from './sites'

export type Tool = 'coppice' | 'hay_cut' | 'moth_trap' | 'nest_box'

const OPENED_BY: Record<string, Tool[]> = { Pioneers: ['coppice', 'hay_cut'], Pollinators: ['moth_trap'], Birds: ['nest_box'] }

export const TOOL_NAMES: Record<Tool, string> = { coppice: 'Coppice', hay_cut: 'Cut hay', moth_trap: 'Moth trap', nest_box: 'Nest box' }

/** The tools a site at this stage has opened. */
export function toolsAt(stage: number): Tool[] {
  return STAGES.slice(1, stage + 1).flatMap(s => OPENED_BY[s.title] ?? [])
}
