/**
 * Goals and the site's stages, checked once per displayed tick: completed goals and new stages send seed, each
 * lesson learned is told once on the goal pin, and a ring points at the control the current goal needs.
 */
import { computed, ref, type Ref } from 'vue'
import type { SimulationEngine } from '@/simulation/SimulationEngine'
import type { Goal } from '@/simulation/GoalsSystem'
import type { Discovery } from '@/game/knowledge'
import { overYear, siteById, stageNeed, STAGES, surveySite } from '@/game/sites'
import { rewardSpecies, REWARD_SEEDS } from '@/game/seeds'
import { list } from '@/game/hexDescription'
import { lacks } from '@/game/lacks'
import { conflicts, lossCause } from '@/game/conflicts'
import { EventType } from '@/simulation/EventJournal'
import { TOOL_NAMES } from '@/game/tools'
import { siteEnding } from '@/game/siteEnding'
import { notedAt } from '@/game/codex'
import type { DigestLine } from '@/game/digest'
import { speciesInfo } from '@/game/speciesInfo'
import { useGoalsStore } from '@/stores/goalsStore'
import { useTutorialStore } from '@/stores/tutorialStore'
import { useProfileStore } from '@/stores/profileStore'
import { useInterventionStore } from '@/stores/interventionStore'
import { useKnowledgeStore } from '@/stores/knowledgeStore'
import { usePointer } from './usePointer'

const SEASONS = ['spring', 'summer', 'autumn', 'winter'] as const
// A restored site's keepsake: seed of its commonest kinds, from its own seed bank.
const KEEPSAKE_KINDS = 3
const KEEPSAKE_SEEDS = 3

export function useProgress(world: {
  engine: Ref<SimulationEngine | null>
  /** Re-read when the world changes. */
  tick: () => number
  /** A toast that discoveries cannot push out. */
  reward: (icon: string, text: string) => void
  announce: (found: Discovery[]) => void
  push: (message: string) => void
}) {
  const goals = useGoalsStore()
  const tutorial = useTutorialStore()
  const profile = useProfileStore()
  const interventions = useInterventionStore()
  const knowledge = useKnowledgeStore()

  /** Lessons done for the first time, told one at a time on the pin. */
  const toTell = ref<Goal[]>([])
  /** The story of a site just restored, told once. */
  const ending = ref<{ title: string; lines: DigestLine[] } | null>(null)

  function evaluate(tick: number) {
    const done = goals.evaluate(tick)
    if (done.length) rewardGoals(done.map(goal => goal.title))
    toTell.value.push(...done.filter(goal => goal.lesson && !tutorial.learned.has(goal.id)))
    if (world.engine.value) reportSite(world.engine.value)
  }

  /** The player did something: note it and check the goals now, not at the next tick (time may be paused). */
  function noteAction(action: string) {
    goals.note(action)
    if (world.engine.value) evaluate(world.engine.value.getCurrentTick())
  }

  function tellNext() {
    const told = toTell.value.shift()
    if (told) tutorial.markLearned(told.id)
  }
  usePointer(computed(() => (tutorial.enabled && !toTell.value.length ? goals.current?.lesson?.pointAt ?? null : null)))

  /** Put seed of a plant the site lacks, favouring what its next stage needs, into the pouch. */
  function giveSeeds(): string | null {
    const sim = world.engine.value
    const species = sim && rewardSpecies(sim.readChunks().values() as any, interventions.seeds, profile.site.habitat, stageNeed(profile.siteProgress.stage))
    if (species) interventions.addSeeds({ [species]: REWARD_SEEDS })
    return species || null
  }

  /** Completed goals each send seed of a plant the site lacks; goals done together make one line. */
  function rewardGoals(titles: string[]) {
    const sent = titles.map(giveSeeds).filter((id): id is string => !!id)
    const seeds = sent.length ? `: ${list(sent.map(id => `${REWARD_SEEDS} ${speciesInfo(id).name}`))} seeds arrive` : ''
    world.reward('icon-plants', `${list(titles)} done${seeds}.`)
  }

  const told = new Set<string>()
  /** Hazards of the past year that a stable site may not weather. */
  function hazards(sim: SimulationEngine) {
    const year = 360 * 1440 / (sim.getConfig().timePerTickMinutes ?? 1440)
    const since = sim.getCurrentTick() - year
    return {
      droughtYear: sim.getEventJournal().getAllEvents().some(e => e.type === EventType.RARE_EVENT && e.tick >= since && (e.data as any)?.kind === 'drought_year'),
      damFailed: [...sim.readChunks().values()].some(chunk => (chunk as any).beaver === 'gone'),
    }
  }

  /** Survey the site and tell the player when it reaches a stage, or slips back from Stable. */
  function reportSite(sim: SimulationEngine) {
    const config = sim.getConfig()
    const seasonIndex = Math.floor(sim.getCurrentTick() * (config.timePerTickMinutes ?? 1440) / 1440 / (config.seasonLengthTicks ?? 90))
    world.announce(knowledge.investigate(profile.currentSite, { season: SEASONS[seasonIndex % 4], chunks: sim.readChunks().values() }, sim.getCurrentTick()))
    const survey = surveySite(sim.readChunks().values() as any, profile.site.habitat)
    const news = profile.update(survey, seasonIndex)
    const troubles = conflicts(sim.readChunks().values() as any, profile.site.habitat)
    // Each conflict is told when it first appears; the Restoration card keeps the worst in view.
    for (const trouble of troubles.filter(t => !told.has(t.id))) {
      told.add(trouble.id)
      world.reward('icon-observe', trouble.text)
    }
    if (news.lost) {
      const text = `${profile.site.name} is stable no more: short of ${list(news.lost)}. ${lossCause(hazards(sim), troubles)}`
      world.reward('icon-observe', text)
      world.push(text)
      profile.save()
      return
    }
    if (!news.reached) return
    const text = news.restored ? `${profile.site.name} is restored.`
      : news.reached === 'Stable' ? `${profile.site.name} is stable again.`
      : `${profile.site.name} has reached a new stage: ${news.reached}.`
    world.reward('icon-diversity', text)
    world.push(text)
    // A stage opens new ways to work the land, kept on every site from now on.
    if (news.tools) world.reward('icon-modify', `For ${news.reached}, you can now ${list(news.tools.map(tool => TOOL_NAMES[tool].toLowerCase()))}: open a hex to use ${news.tools.length === 1 ? 'it' : 'them'}.`)
    if (news.unlocked) world.reward('icon-observe', `${siteById(news.unlocked)?.name} is open to you.`)
    // Seed the site set itself goes with the player, keeping where it came from.
    if (news.restored) {
      const kept = interventions.saveSeed(KEEPSAKE_KINDS, KEEPSAKE_SEEDS)
      if (kept.length) world.reward('icon-plants', `From its own soil you keep seed of ${list(kept)}. Sown elsewhere, it remembers ${profile.site.name}.`)
      ending.value = siteEnding({
        name: profile.site.name,
        first: profile.siteProgress.first ?? survey,
        now: overYear(survey, profile.siteProgress.recent),
        tags: Object.values(sim.getTags()),
        crosses: sim.getCrosses().length,
        noted: notedAt(knowledge.knowledge, profile.currentSite),
        beaver: [...sim.readChunks().values()].some(chunk => (chunk as any).beaver),
        keepsake: kept,
        next: news.unlocked && siteById(news.unlocked)?.name,
        dayTicks: 1440 / (config.timePerTickMinutes ?? 1440),
        tick: sim.getCurrentTick(),
      })
    }
    profile.save()
  }

  const nextStageGoal = computed(() => {
    const stage = STAGES[profile.siteProgress.stage + 1]
    const sim = world.engine.value
    if (!stage || !sim) return null
    void world.tick()
    return stage.goal(surveySite(sim.readChunks().values() as any, profile.site.habitat), profile.site.targets, profile.siteProgress)
  })

  /** The trouble that holds the most hexes: named on the Restoration card, marked on the map. */
  const worst = computed(() => {
    void world.tick()
    return world.engine.value ? conflicts(world.engine.value.readChunks().values() as any, profile.site.habitat)[0] : undefined
  })

  /** What the land lacks most, for the stage ahead. */
  const lacking = computed(() => {
    const sim = world.engine.value
    if (!sim) return []
    void world.tick()
    const chunks = [...sim.readChunks().values()] as any[]
    return [...(worst.value ? [worst.value.text] : []), ...lacks(chunks, stageNeed(profile.siteProgress.stage)).map(lack => lack.text)].slice(0, 2)
  })

  return { toTell, ending, evaluate, noteAction, tellNext, nextStageGoal, lacking, worst }
}
