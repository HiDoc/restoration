/**
 * The story told when a site is restored: how it was, how it is, what the player did there, and the way on. Read
 * from the site's first and last surveys and the player's own records; nothing is written per site.
 */
import type { DigestLine } from './digest'
import type { Tag } from './journal'
import { list } from './hexDescription'
import type { SiteSurvey } from './sites'

export interface SiteRecord {
  name: string
  first: SiteSurvey
  now: SiteSurvey
  /** Every plant the player followed here. */
  tags: Tag[]
  crosses: number
  /** Firsts noted in the calendar. */
  noted: number
  beaver: boolean
  /** Seed the player keeps from the site's own soil. */
  keepsake: string[]
  next?: string
  /** Days per tick, and the tick now, to tell a plant's age. */
  dayTicks: number
  tick: number
}

const kinds = (n: number, what: string) => `${n} ${n === 1 ? `kind of ${what}` : `kinds of ${what}`}`
const told = (s: SiteSurvey) =>
  `plants in ${s.coveredHexes} of ${s.hexes} hexes, ${kinds(s.plantKinds, 'plant')}, ${s.pollinatorKinds ? kinds(s.pollinatorKinds, 'pollinator') : 'no pollinators'}, ${s.birdKinds ? kinds(s.birdKinds, 'bird') : 'no birds'}`

export function siteEnding(site: SiteRecord): { title: string; lines: DigestLine[] } {
  const lines: DigestLine[] = [
    { icon: 'decline', text: `When you came: ${told(site.first)}.` },
    { icon: 'spread', text: `Now: ${told(site.now)}.` },
  ]
  const sown = site.tags.filter(tag => tag.reason === 'planted')
  if (sown.length) {
    const living = sown.filter(tag => !tag.died)
    const oldest = living.reduce<Tag | undefined>((a, b) => (!a || b.taggedTick < a.taggedTick ? b : a), undefined)
    const age = oldest && Math.floor((site.tick - oldest.taggedTick) / site.dayTicks)
    lines.push({
      icon: 'seed',
      text: `You sowed ${sown.length} ${sown.length === 1 ? 'plant' : 'plants'} that came up; ${living.length} still ${living.length === 1 ? 'grows' : 'grow'}.${oldest ? ` The oldest, ${oldest.name ?? oldest.label}, is ${age} days old.` : ''}`,
    })
  }
  if (site.crosses) lines.push({ icon: 'interaction', text: `Your notebook holds ${site.crosses} ${site.crosses === 1 ? 'cross' : 'crosses'}.` })
  if (site.noted) lines.push({ icon: 'flower', text: `${site.noted} ${site.noted === 1 ? 'first' : 'firsts'} noted in your calendar.` })
  if (site.beaver) lines.push({ icon: 'weather', text: 'The beaver you let go reshaped the water: its dam is part of the land now.' })
  if (site.keepsake.length) lines.push({ icon: 'seed', text: `You keep seed from its own soil: ${list(site.keepsake)}.` })
  lines.push({
    icon: 'corridor',
    text: site.next
      ? `${site.next} is open to you: choose it under Sites. ${site.name} stays open for your experiments.`
      : `${site.name} stays open for your experiments.`,
  })
  return { title: `${site.name} is restored`, lines }
}
