import { describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry'
import { EventType } from '@/simulation/EventJournal'
import { useInterventionStore } from '@/stores/interventionStore'
import { useKnowledgeStore } from '@/stores/knowledgeStore'
import { useGoalsStore } from '@/stores/goalsStore'
import { advance, elevationOf, overYear, phOf, shortfall, siteById, STABLE, stageNeed, STAGES, surveySite, type SiteProgress } from '@/game/sites'
import { habitatFit, REWARD_SEEDS, rewardSpecies } from '@/game/seeds'
import { codexTotals, notedAt } from '@/game/codex'
import { isRipe } from '@/game/traits'
import { fruitingBodies, listen, neighbours, photograph, visibleFirsts } from '@/game/watching'
import { describeHex } from '@/game/hexDescription'
import { lacks } from '@/game/lacks'
import { conflicts } from '@/game/conflicts'
import { toolsAt } from '@/game/tools'
import { siteEnding } from '@/game/siteEnding'
import { bedFrom } from '@/game/fieldwork'
import catalogue from '@/database/catalogue.json'
import { crossBarrier } from '@/game/hybrids'
import type { Season } from '@/simulation/SpeciesRegistry'

/**
 * A scripted player plays each site for ten years, as a patient player would: sows what the pouch holds where
 * it fits, watches (listens and photographs) every week, collects ripe seed in autumn and sows it, and makes a
 * cross each spring. It reports how the site and the Codex come along, for tuning.
 */
const YEARS = 10
const WATER_BORNE = catalogue.plants.filter(plant => plant.seedDispersal === 'water').map(plant => plant.id)
// What a beaver eats, by genus, and the lands with water running to dam.
const BEAVER_FOOD = new Set(catalogue.plants.filter(plant => ['Salix', 'Betula', 'Alnus', 'Corylus'].includes(plant.genus)).map(plant => plant.id))
const RUNNING_WATER = ['brook', 'valley', 'basin']
const WEEK = 7
const SEASONS: Season[] = ['spring', 'summer', 'autumn', 'winter']

/** Where the scripted player releases the beaver: by the most it eats (as a player reading the banks would), or
 * at the lowest or highest hex water runs on from, to check that any choice leaves the site restorable. */
type Lodge = 'food' | 'lowest' | 'highest'

function play(siteId: string, lodgeAt: Lodge = 'food', answer = true) {
  setActivePinia(createPinia())
  const site = siteById(siteId)!
  const engine = new SimulationEngine({
    worldWidth: site.world.width, worldHeight: site.world.height, chunkSize: 32, tickRate: 10, masterSeed: site.world.seed,
    maxActiveChunks: site.world.width * site.world.height, seasonLengthTicks: 90, timePerTickMinutes: 1440, site: site.id,
  })
  engine.applyScenarioConditions({ biomeStates: site.conditions, elevation: elevationOf(site), ph: phOf(site), establishedSpecies: site.established, initialSpecies: site.established })
  const pouch = useInterventionStore()
  pouch.initialize(engine)
  pouch.addSeeds(site.starterSeeds)
  const knowledge = useKnowledgeStore()
  const goals = useGoalsStore()
  goals.initialize(engine, site.id, () => knowledge.summary)

  // A small deterministic stream for the player's choices.
  let seed = 12345
  const rand = () => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) / 2 ** 32)
  const hexes = () => [...engine.readChunks().values()] as any[]
  // As in the game, what the player does is noted for the goals.
  const act = (hex: any, type: any, data: Record<string, unknown>) => {
    const done = pouch.executeIntervention({ chunkId: hex.id, x: 0.5, y: 0.5, type, data })
    if (done) goals.note(type)
    return done
  }

  let progress: SiteProgress = { stage: 0, heldSeasons: 0 }
  const stageDay: Record<string, number> = {}
  const earlyLacks: Record<number, string[]> = {}
  let ending: string[] = []
  const rewards: string[] = []
  const deaths: Record<string, number> = {}
  // Tools opened so far, remedies used, and how stability held.
  const opened = new Set<string>()
  const remedies: Record<string, number> = {}
  let stableSeasons = 0
  let lost = 0
  const rare: string[] = []
  const shortSeasons: string[] = []
  const grassland = ['meadow', 'dry_grassland'].includes(site.habitat)
  const timeline: Array<Record<string, unknown>> = []
  let lastTick = 0

  for (let day = WEEK; day <= YEARS * 360; day += WEEK) {
    engine.advance(WEEK)
    const season = SEASONS[Math.floor(day / 90) % 4]
    knowledge.observe(engine)

    // Where one plant takes over away from grassland, sow the rarest other ground plant that fits, as the card advises.
    if (answer && !grassland) {
      for (const id of conflicts(hexes(), site.habitat).find(conflict => conflict.id === 'taking_over')?.hexes ?? []) {
        const hex = hexes().find(hex => hex.id === id)
        const here: Record<string, number> = {}
        hex.species.forEach((p: any) => { here[p.speciesId] = (here[p.speciesId] ?? 0) + 1 })
        const rarest = Object.keys(pouch.seeds).filter(species => {
          const def = SpeciesRegistry.getInstance().getSpecies(species)
          return def && ['grass', 'herb'].includes(def.category) && (here[species] ?? 0) < 8 && habitatFit(def, hex).good
        }).sort((a, b) => (here[a] ?? 0) - (here[b] ?? 0))[0]
        if (rarest && act(hex, 'plant', { speciesId: rarest })) remedies.sown = (remedies.sown ?? 0) + 1
      }
    }
    // Sow: one seed of each kind in the pouch where it fits best (the emptiest fitting hex).
    for (const species of Object.keys(pouch.seeds)) {
      const def = SpeciesRegistry.getInstance().getSpecies(species)
      if (!def) continue
      const fits = hexes().filter(hex => habitatFit(def, hex).good && hex.species.size < 40)
      const target = fits.sort((a, b) => a.species.size - b.species.size)[0]
      if (target) act(target, 'plant', { speciesId: species })
    }
    // Watch: listen where most animals are, and photograph the animals of one hex.
    const lively = hexes().sort((a, b) => Object.keys(b.fauna ?? {}).length - Object.keys(a.fauna ?? {}).length)[0]
    if (lively) {
      knowledge.listenedTo(listen(hexes(), lively), engine.getCurrentTick())
      goals.note('listen')
      for (const [animal, count] of Object.entries((lively.fauna ?? {}) as Record<string, number>)) {
        if (count < 1) continue
        const shot = photograph(lively, animal, rand)
        knowledge.photographed({ subject: animal, ...shot, habitat: describeHex(lively).habitat, site: site.id, tick: day, when: '' }, lively.id)
      }
    }
    // Sample a hex not yet sampled, tag a plant, and note the firsts in view, each week.
    const unsampled = hexes().find(hex => !hex.sample)
    if (unsampled) act(unsampled, 'sample', {})
    const tagless = hexes().find(hex => hex.species.size > 0)
    if (tagless && Object.keys(engine.getTags()).length < 6) {
      let oldest: any
      tagless.species.forEach((plant: any) => { if (!engine.getTags()[plant.id] && (!oldest || plant.age > oldest.age)) oldest = plant })
      if (oldest) act(tagless, 'tag', { instanceId: oldest.id })
    }
    for (const hex of hexes()) {
      for (const first of visibleFirsts(hex, knowledge.knowledge)) knowledge.noted(site.id, first.species, Math.floor(day / 360), first.phase, day % 360)
    }
    // Look closely at fruiting fungi wherever they are.
    for (const hex of hexes()) {
      if (hex.fruiting?.length) knowledge.inspectedFungi(fruitingBodies(hex), season, engine.getCurrentTick(), hex.id)
    }
    // Collect fully ripe seed in autumn, a few plants at a time, of kinds the pouch is short of.
    if (season === 'autumn') {
      for (const hex of hexes()) {
        const ripe: string[] = []
        hex.species.forEach((plant: any) => { if (isRipe(plant, 0.7) && (pouch.seeds[plant.speciesId] ?? 0) < 3 && ripe.length < 2) ripe.push(plant.id) })
        if (ripe.length) act(hex, 'collect', { instanceIds: ripe })
      }
    }
    // Cross two flowering plants that can cross, once each spring.
    // One week in mid-spring, when most flowers are open.
    if (season === 'spring' && day % 90 >= 28 && day % 90 < 28 + WEEK) {
      for (const hex of hexes()) {
        const open: any[] = []
        engine.readChunksDetailed().get(hex.id)?.species.forEach((p: any) => { if (p.phenologyStage === 'flowering') open.push(p) })
        const reg = SpeciesRegistry.getInstance()
        const mother = open.find(p => !p.pollen)
        // Another species of the genus if one is in flower, else another plant of the same species.
        const crosses = (p: any) => p.id !== mother.id && !crossBarrier(reg.getSpecies(mother.speciesId), reg.getSpecies(p.speciesId))
        const father = mother && (open.find(p => crosses(p) && p.speciesId !== mother.speciesId) ?? open.find(crosses))
        if (mother && father && act(hex, 'cross', { mother: mother.id, father: father.id, prediction: {} })) break
      }
    }
    // Release the beaver in the first month where water runs on past the most of what it eats.
    if (day === 2 * WEEK && RUNNING_WATER.includes(site.world.terrain ?? '')) {
      const food = (hex: any) => neighbours(hex.x, hex.y).concat([[hex.x, hex.y]])
        .map(([x, y]) => engine.readChunk(x, y)).filter(Boolean)
        .reduce((n, near: any) => { let k = 0; near.species.forEach((p: any) => { if (BEAVER_FOOD.has(p.speciesId)) k++ }); return n + k }, 0)
      const rank = { food: (a: any, b: any) => food(b) - food(a), lowest: (a: any, b: any) => a.elevation - b.elevation, highest: (a: any, b: any) => b.elevation - a.elevation }
      const lodge = hexes().filter(hex => hex.bed).sort(rank[lodgeAt])[0]
      if (lodge) act(lodge, 'beaver', {})
    }
    // Trace the water once from the highest hex, in the first month; search its strandline each season, taking
    // a seed from upstream where a stream flows in (the first such kind, where the game picks at random).
    if (day === 4 * WEEK) act(hexes().sort((a, b) => b.elevation - a.elevation)[0], 'trace', {})
    if (day % 90 < WEEK) {
      for (const course of hexes().filter(hex => hex.charted)) {
        const end = bedFrom(hexes(), course.id).pop()
        const here = new Set([...Object.keys(pouch.seeds), ...hexes().flatMap(hex => { const ids: string[] = []; hex.species.forEach((p: any) => ids.push(p.speciesId)); return ids })])
        const beyond = ['brook', 'valley'].includes(site.world.terrain ?? '') ? WATER_BORNE.find(id => !here.has(id)) : undefined
        if (end) act(end, 'strandline', beyond ? { beyond } : {})
      }
    }
    // Succession answered as a warden would: a hay meadow is cut every year in late summer, once seed has set,
    // which also takes the regrowth of cut shrubs; scrub and shade are coppiced in winter.
    if (answer) {
      const late = (from: number) => day % 360 >= from && day % 360 < from + WEEK
      const use = (remedy: string, ids: string[]) => {
        for (const id of ids) if (act(hexes().find(hex => hex.id === id), remedy, {})) remedies[remedy] = (remedies[remedy] ?? 0) + 1
      }
      if (late(161) && opened.has('hay_cut') && grassland) use('hay_cut', hexes().map(hex => hex.id))
      if (late(301) && opened.has('coppice')) {
        for (const conflict of conflicts(hexes(), site.habitat)) if (conflict.id === 'shade' || conflict.id === 'scrub') use('coppice', conflict.hexes)
      }
    }
    // Goals and their rewards, as the game gives them: the game checks each day, so a week holds seven checks.
    for (let check = 0; check < WEEK; check++) {
      for (const goal of goals.evaluate(engine.getCurrentTick())) {
        const species = rewardSpecies(engine.readChunks().values() as any, pouch.seeds, site.habitat, stageNeed(progress.stage))
        if (species) pouch.addSeeds({ [species]: REWARD_SEEDS })
        rewards.push(`day ${day + check}: ${goal.title} → ${species}`)
      }
    }
    // The site's stage.
    const survey = surveySite(engine.readChunks().values() as any, site.habitat)
    const was = progress.stage
    progress = advance(progress, survey, site.targets, day % 90 < WEEK)
    toolsAt(progress.stage).forEach(tool => opened.add(tool))
    if (was === STABLE && progress.stage < STABLE) lost += 1
    // What keeps a site from Stable, or costs it Stable, at each season change from Birds on.
    if (day % 90 < WEEK && progress.stage >= STABLE - 1) {
      const short = shortfall(overYear(survey, progress.recent), site.targets, site.habitat)
      if (short.length) shortSeasons.push(`${day}:${short.join('+')}`)
    }
    if (day % 90 < WEEK && progress.stage === STABLE) stableSeasons += 1
    const title = STAGES[progress.stage].title
    if (!(title in stageDay)) {
      stageDay[title] = day
      // A new stage opens tools, as in the game.
      if (day > WEEK) rewards.push(`day ${day}: stage ${title} → ${toolsAt(progress.stage).join(', ') || 'none'}`)
      if (progress.stage === STABLE) {
        const keepsake = pouch.saveSeed(3, 3)
        rewards.push(`day ${day}: keepsake → ${keepsake.join(', ') || 'none'}`)
        ending = siteEnding({
          name: site.name, first: progress.first ?? survey, now: overYear(survey, progress.recent), tags: Object.values(engine.getTags()), crosses: engine.getCrosses().length,
          noted: notedAt(knowledge.knowledge, site.id), beaver: hexes().some(hex => hex.beaver), keepsake, next: site.unlocks && siteById(site.unlocks)?.name, dayTicks: 1, tick: engine.getCurrentTick(),
        }).lines.map(line => line.text)
      }
    }
    // What the land lacks early on, while the player is still filling its gaps.
    if ([WEEK, 4 * WEEK, 13 * WEEK, 26 * WEEK].includes(day)) earlyLacks[day] = lacks(hexes(), stageNeed(progress.stage), 4).map(lack => lack.id)
    // Deaths by cause.
    for (const event of engine.getEventJournal().getAllEvents()) {
      if (event.tick > lastTick && event.type === EventType.RARE_EVENT) rare.push(`${event.tick}:${(event.data as any).kind}`)
      if (event.tick <= lastTick || event.type !== EventType.SPECIES_DIE) continue
      const cause = (event.data as { cause?: string })?.cause ?? '?'
      deaths[cause] = (deaths[cause] ?? 0) + 1
    }
    lastTick = engine.getCurrentTick()
    if (Math.floor(day / 360) > Math.floor((day - WEEK) / 360)) {
      const totals = codexTotals(knowledge.knowledge)
      const fruiting = hexes().filter(hex => hex.fruiting?.length || Object.values(hex.fungi ?? {}).some((e: any) => e >= 0.3)).length
      timeline.push({
        year: Math.floor(day / 360),
        stage: title,
        ...survey,
        codex: Object.fromEntries(Object.entries(totals).map(([k, v]) => [k, `${v.known}/${v.total}`])),
        fungalHexes: fruiting,
        lacks: lacks(hexes(), stageNeed(progress.stage), 4).map(lack => lack.id),
        conflicts: conflicts(hexes(), site.habitat).map(conflict => `${conflict.id}:${conflict.hexes.length}`),
        habitats: Object.entries(hexes().reduce((n: Record<string, number>, hex) => ({ ...n, [describeHex(hex).habitat]: (n[describeHex(hex).habitat] ?? 0) + 1 }), {})).map(([k, v]) => `${k}:${v}`).join(' '),
        pouch: Object.values(pouch.seeds).reduce((a, b) => a + b, 0),
      })
    }
  }
  return { site: site.id, stageDay, pacing: pacing(rewards), stability: { stableSeasons, lost, remedies, shortSeasons }, rare, earlyLacks, ending, timeline, rewards, deaths, goalsLeft: [goals.current?.id, ...goals.later.map(goal => goal.id)].filter(Boolean) }
}

/** How rewards are spread: the most in one week, the longest wait in the first three years, the last goal's day. */
function pacing(rewards: string[]) {
  const days = rewards.map(line => Number(line.match(/^day (\d+)/)![1]))
  const goalDays = rewards.filter(line => !line.includes(': stage ')).map(line => Number(line.match(/^day (\d+)/)![1]))
  const perWeek = new Map<number, number>()
  for (const day of days) perWeek.set(Math.floor(day / WEEK), (perWeek.get(Math.floor(day / WEEK)) ?? 0) + 1)
  const early = [0, ...days.filter(day => day <= 3 * 360), 3 * 360]
  return {
    mostInAWeek: Math.max(0, ...perWeek.values()),
    longestWaitYears1to3: Math.max(...early.slice(1).map((day, i) => day - early[i])),
    lastGoalDay: Math.max(0, ...goalDays),
  }
}

describe('ten-year playthroughs', () => {
  it.each(['meadow', 'woodland', 'wetland', 'chalk'])('%s', siteId => {
    const report = play(siteId)
    console.log(`PLAYTHROUGH ${JSON.stringify(report, null, 1)}`)
  }, 600_000)
})

// The remedies matter: the same sites left to succession, to compare with the answered runs above.
describe('ten-year playthroughs, succession left alone', () => {
  it.each(['meadow', 'woodland', 'wetland', 'chalk'])('%s', siteId => {
    const report = play(siteId, 'food', false)
    console.log(`ALONE ${JSON.stringify({ site: report.site, stageDay: report.stageDay, stability: report.stability, last: report.timeline[report.timeline.length - 1] })}`)
  }, 600_000)
})

// Restoration as a puzzle: wherever the beaver settles, the site can still be restored.
describe('a site stays restorable wherever its beaver goes', () => {
  it.each([['meadow', 'lowest'], ['meadow', 'highest'], ['woodland', 'lowest'], ['woodland', 'highest'], ['wetland', 'lowest'], ['wetland', 'highest']] as const)('%s, beaver at the %s hex', (siteId, lodgeAt) => {
    const report = play(siteId, lodgeAt)
    console.log(`LODGE ${siteId} ${lodgeAt} ${JSON.stringify(report.stageDay)}`)
    expect(report.stageDay.Stable).toBeDefined()
  }, 600_000)
})
