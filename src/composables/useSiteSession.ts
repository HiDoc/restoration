/**
 * The site being played: founding it fresh, saving and loading it, and travelling to another site with the pouch.
 * Each site keeps its own saves; the Codex is the player's and is never rolled back.
 */
import { reactive, ref } from 'vue'
import { SimulationEngine } from '@/simulation/SimulationEngine'
import { initializeSimulationRuntime } from '@/simulation/rust/SimulationRuntime'
import { SimDB, type SimSnapshot } from '@/persistence/SimDB'
import { elevationOf, phOf } from '@/game/sites'
import type { Discovery } from '@/game/knowledge'
import { useKnowledgeStore } from '@/stores/knowledgeStore'
import { useInterventionStore } from '@/stores/interventionStore'
import { useGoalsStore } from '@/stores/goalsStore'
import { useTutorialStore } from '@/stores/tutorialStore'
import { useProfileStore } from '@/stores/profileStore'
import type { useSimulation } from './useSimulation'
import type { useOptions } from './useOptions'
import type { useShift } from './useShift'

const FORMAT = 'ecosim-game-v2'

export function useSiteSession(world: {
  sim: ReturnType<typeof useSimulation>
  options: ReturnType<typeof useOptions>
  shift: ReturnType<typeof useShift>
  /** A world was founded or loaded: the view starts afresh around it. */
  opened: (founded: boolean) => void
  notify: (icon: string, text: string) => void
  announce: (found: Discovery[]) => void
  push: (message: string) => void
}) {
  const { sim, options, shift } = world
  const knowledge = useKnowledgeStore()
  const interventions = useInterventionStore()
  const goals = useGoalsStore()
  const tutorial = useTutorialStore()
  const profile = useProfileStore()

  const initializationError = ref<string | null>(null)
  const isSaving = ref(false)
  const isLoadingSnapshot = ref(false)
  const saveNotice = ref('')
  const persist = reactive({ interval: 50, lastSavedTick: null as number | null })
  let db: SimDB | null = null
  let version = 0

  /** Open the current site where it was last saved, or found it. */
  async function init() {
    const mine = ++version
    sim.pause()
    sim.isInitializing.value = true
    initializationError.value = null
    sim.runtimeError.value = null
    try {
      await initializeSimulationRuntime()
      if (mine !== version) return
      initializeWorld()
      const snap = db ? await db.loadLatest(profile.currentSite).catch(() => null) : null
      if (snap && mine === version) {
        try {
          applySnapshot(snap)
        } catch (error) {
          // A save from an older version the engine can no longer read: start the site afresh.
          console.warn('Saved ecosystem could not be opened:', error)
          initializeWorld()
          // Saved at once, so the fresh site is the latest save and the message comes only this once.
          await saveSnapshot()
          saveNotice.value = `Your saved ${profile.site.name} is from an older version of EcoSim and could not be opened, so the site starts afresh. Your Codex is kept.`
        }
      }
    } catch (error) {
      initializationError.value = error instanceof Error ? error.message : String(error)
      console.error('Ecosystem initialization failed:', error)
    } finally {
      if (mine === version) sim.isInitializing.value = false
    }
  }

  /** Stop any init in flight from touching the view (it was unmounted). */
  const abandon = () => { version += 1 }

  /** Found the current site fresh, carrying the pouch in if the player arrived from another site. */
  function initializeWorld(carriedPouch?: unknown[]) {
    const site = profile.site
    sim.width.value = options.options.worldWidth = site.world.width
    sim.height.value = options.options.worldHeight = site.world.height
    const engine = new SimulationEngine({
      worldWidth: site.world.width,
      worldHeight: site.world.height,
      chunkSize: 32,
      tickRate: 10,
      masterSeed: site.world.seed,
      maxActiveChunks: site.world.width * site.world.height,
      seasonLengthTicks: 90,
      timePerTickMinutes: 1440,
      site: site.id,
    })
    sim.engine.value = engine
    engine.applyScenarioConditions({ biomeStates: site.conditions, elevation: elevationOf(site), ph: phOf(site), establishedSpecies: site.established, initialSpecies: site.established })
    engine.activateAllChunks()
    shift.reset()
    if (!db && typeof indexedDB !== 'undefined') db = new SimDB()

    // Knowledge belongs to the player and grows across sites; only a first game learns its start without fanfare.
    const firstGame = Object.keys(knowledge.knowledge.species).length === 0
    knowledge.followWorld(engine)
    const found = knowledge.observe(engine)
    if (!firstGame) world.announce(found)

    interventions.reset()
    interventions.initialize(engine)
    if (carriedPouch) interventions.carryPouch(carriedPouch)
    if (profile.arrive(site.id)) interventions.addSeeds(site.starterSeeds)
    goals.initialize(engine, site.id, () => knowledge.summary)
    tutorial.initializeTutorial()

    sim.updateStats()
    world.opened(true)
    sim.loop.setStepMs(options.options.tickMs)
    sim.loop.setSuspended(document.hidden)
  }

  async function saveSnapshot() {
    const engine = sim.engine.value
    if (!engine || isSaving.value) return
    if (!db) {
      saveNotice.value = 'Saving is unavailable in this browser.'
      return
    }
    isSaving.value = true
    const tick = engine.getCurrentTick()
    try {
      // Store data only: Vue proxies and goal evaluator functions cannot be cloned by IndexedDB.
      const state = JSON.parse(JSON.stringify({
        format: FORMAT,
        engine: engine.exportState(),
        knowledge: knowledge.exportState(),
        interventions: interventions.exportState(),
        goals: goals.exportState(),
        options: { ...options.options },
        extinctionGraceUntilTick: shift.shift.graceUntil,
      }))
      const id = await db.saveSnapshot({ siteId: profile.currentSite, createdAt: Date.now(), tick, state })
      profile.save()
      persist.lastSavedTick = tick
      saveNotice.value = `Ecosystem saved at day ${tick}.`
      world.push(`💾 Saved snapshot #${id} @ tick ${tick}`)
    } catch (error) {
      saveNotice.value = 'The ecosystem could not be saved. Check available browser storage and try again.'
      console.error('Snapshot save failed:', error)
    } finally {
      isSaving.value = false
    }
  }

  async function loadLatestSnapshot() {
    if (!sim.engine.value || isLoadingSnapshot.value) return
    if (!db) {
      saveNotice.value = 'Saved ecosystems are unavailable in this browser.'
      return
    }
    sim.pause()
    isLoadingSnapshot.value = true
    try {
      const snap = await db.loadLatest(profile.currentSite)
      if (!snap) {
        saveNotice.value = 'No saved ecosystem yet. Use Save to create one.'
        return
      }
      applySnapshot(snap)
      saveNotice.value = `Ecosystem loaded at day ${snap.tick}. Press Play when ready.`
    } catch (error) {
      saveNotice.value = 'The saved ecosystem could not be loaded. Your simulation is paused.'
      console.error('Snapshot load failed:', error)
    } finally {
      isLoadingSnapshot.value = false
    }
  }

  /** Replace the world with a saved one of the current site. */
  function applySnapshot(snap: SimSnapshot) {
    const engine = sim.engine.value
    if (!engine) return
    const state = snap.state
    const legacy = state?.format !== FORMAT
    engine.importState(legacy ? state : state.engine)
    knowledge.followWorld(engine)
    if (legacy) {
      interventions.reset()
      interventions.initialize(engine)
    } else {
      interventions.importState(state.interventions)
    }
    goals.initialize(engine, profile.site.id, () => knowledge.summary)
    if (!legacy) {
      goals.importState(state.goals)
      options.applySaved(state.options)
    }
    const config = engine.getConfig()
    sim.width.value = options.options.worldWidth = config.worldWidth
    sim.height.value = options.options.worldHeight = config.worldHeight
    shift.reset(legacy ? engine.getCurrentTick() + 50 : state.extinctionGraceUntilTick)
    sim.runtimeError.value = null
    sim.updateStats()
    world.opened(false)
    world.push(`📥 Loaded snapshot #${snap.id} @ tick ${snap.tick}`)
  }

  /** Move to another site: save this one, carry the pouch, and resume the target where it was left or found it. */
  async function travel(siteId: string) {
    const engine = sim.engine.value
    if (!engine || siteId === profile.currentSite) return
    sim.pause()
    await saveSnapshot()
    const pouch = engine.exportPouch()
    profile.currentSite = siteId
    const snap = db ? await db.loadLatest(siteId) : null
    if (snap) {
      applySnapshot(snap)
      interventions.carryPouch(pouch)
      profile.arrive(siteId)
    } else {
      initializeWorld(pouch)
    }
    // Saved on arrival too, so the site's latest save holds the pouch the player carried in.
    await saveSnapshot()
    world.notify('icon-observe', `You arrive at ${profile.site.name}.`)
  }

  const canAutoSave = () => !!db

  return { initializationError, isSaving, isLoadingSnapshot, saveNotice, persist, init, abandon, saveSnapshot, loadLatestSnapshot, travel, canAutoSave }
}
