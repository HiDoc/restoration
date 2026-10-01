<template>
  <div class="flex h-screen flex-col text-slate-100 overflow-hidden" :class="viewMode === 'contemplative' ? 'bg-transparent' : 'bg-slate-950/95'">
    <div v-if="isInitializing || initializationError || !engine" class="m-auto max-w-md px-6 text-center" role="status" aria-live="polite">
      <p class="text-lg font-semibold">{{ initializationError ? 'The ecosystem could not load' : 'Preparing your ecosystem…' }}</p>
      <p v-if="initializationError" class="mt-3 text-sm text-slate-300">Check your connection, then try again.</p>
      <button v-if="initializationError" type="button" class="sci-btn mt-5 px-4 py-2" @click="init">Try again</button>
    </div>
    <template v-else>
    <div v-if="runtimeError" class="border-b border-rose-400/30 bg-slate-950 px-4 py-3 text-sm text-rose-100" role="alert">
      The simulation stopped unexpectedly. Load a saved ecosystem or restart to continue.
      <button type="button" class="sci-btn ml-3 px-3 py-1" @click="loadLatestSnapshot">Load</button>
      <button type="button" class="sci-btn ml-2 px-3 py-1" @click="restart">Restart</button>
    </div>
    <!-- Contemplative View -->
    <template v-if="viewMode === 'contemplative'">
      <!-- Floating Controls -->
      <FloatingControls
        :is-running="isRunning"
        :season-name="(stats as any).seasonName ?? 'Season'"
        :current-year="currentYear"
        :speed="options.tickMs"
        :year-progress="yearProgress"
        :blocked="extinction.triggered || !!runtimeError"
        :saving="isSaving"
        :loading="isLoadingSnapshot"
        :view-mode="viewMode"
        @toggle-play="toggleRunState"
        @decrease-speed="decreaseSpeed"
        @increase-speed="increaseSpeed"
        @step="stepOnce"
        @save="saveSnapshot"
        @load="loadLatestSnapshot"
        @sites="showSites = true"
        @toggle-view-mode="toggleViewMode"
      />

      <!-- Fullscreen Ecosystem Canvas -->
      <main class="flex-1 flex items-center justify-center overflow-hidden contemplative-canvas">
        <ChunkGrid
          :chunk-grid="displayChunkGrid"
          :width="width"
          :show-labels="false"
          :viz-mode="'rgb'"
          :engine="engine"
          :selected="selected"
          :season-name="(stats as any).seasonName ?? 'Season'"
          :contemplative="true"
          @select="onSelectChunk"
        />
        <HexCard v-if="hexCard" v-bind="hexCard" class="fixed right-4 top-24 z-20 max-h-[calc(100vh-8rem)] w-72" v-on="hexCardEvents" />
      </main>
    </template>

    <!-- Analytical View (Original Layout) -->
    <template v-else>
    <div class="nouveau flex min-h-0 flex-1 flex-col">
      <SiteMasthead :season-label="seasonLabel" :season-index="seasonIndex" :year="currentYear" :day="simDays" @codex="openCodex('plant')" @calm="toggleViewMode" @sites="showSites = true" />

      <!-- Phone: one column, map first. Tablet: the map beside one column of panels. Laptop and up: three columns. -->
      <main class="grid min-h-0 flex-1 auto-rows-max grid-cols-1 gap-3 overflow-y-auto p-2 sm:p-3 md:grid-cols-[minmax(0,1fr)_17rem] md:grid-rows-[minmax(0,1fr)_minmax(0,1fr)] md:overflow-hidden lg:grid-rows-[minmax(0,1fr)] lg:grid-cols-[15rem_minmax(0,1fr)_18rem]">

        <!-- Workflow, overlays, time, interventions -->
        <aside class="order-2 flex min-h-0 flex-col gap-2 md:order-none md:col-start-2 md:row-start-1 md:overflow-y-auto lg:col-start-auto lg:row-start-auto">
          <GoalsPanel
            class="max-md:order-last"
            :current="goalsStore.current"
            :later="goalsStore.later"
            :value="goalsStore.current ? goalsStore.values[goalsStore.current.id] ?? 0 : 0"
            :done-count="goalsStore.doneCount"
            @focus="goalsStore.focus"
          />

          <TimeCard :running="isRunning" :blocked="timeBlocked" :advancing="!!advancing" :frames="historyFrames" :shown="selectedHistoryIndex" @toggle="toggleRunState" @advance="advanceTime" @scrub="onScrubHistory" />

          <InterventionsCard v-model:choice="pouchChoice" :armed="interventionStore.selectedIntervention" :pouch="pouch" @toggle="toggleIntervention" />
        </aside>

        <!-- Hex world map -->
        <section class="chunk-grid-container relative order-1 min-h-[22rem] sm:min-h-[26rem] md:order-none md:col-start-1 md:row-span-2 md:row-start-1 md:min-h-0 lg:col-start-auto lg:row-span-1 lg:row-start-auto">
          <div class="nv-map-frame h-full min-h-[22rem] sm:min-h-[26rem] md:min-h-0">
            <ChunkGrid
              :chunk-grid="displayChunkGrid"
              :width="width"
              :show-labels="false"
              :viz-mode="options.vizMode"
              :engine="engine"
              :selected="selected"
              :trace="trace"
              :courses="courses"
              :flight="followFlight"
              :marks="mapMarks"
              :season-name="(stats as any).seasonName ?? 'Spring'"
              tessellated
              @select="onSelectChunk"
            />
          </div>

          <div v-if="follow.active.value" class="nv-panel-dark absolute left-3 top-3 max-w-xs p-3 sm:left-5 sm:top-5" role="status">
            <p class="font-bold">Following the {{ speciesInfo(follow.animal.value!).name }}</p>
            <p class="nv-small">{{ follow.landing.value ? 'Where did it land? Pick the hex.' : 'Watch where it flies…' }} ({{ follow.hops.value }} of {{ HOPS }})</p>
            <button type="button" class="nv-link nv-small mt-1" @click="follow.cancel()">Stop following</button>
          </div>
          <GoalPin v-else :goal="goalsStore.current" :value="goalsStore.current ? goalsStore.values[goalsStore.current.id] ?? 0 : 0" :told="toTell[0] ?? null" @next="tellNext" />
          <!-- On the map beside the hex; on a phone a sheet above the dock -->
          <HexCard
            v-if="hexCard"
            v-bind="hexCard"
            class="absolute right-3 top-3 z-20 max-h-[calc(100%-1.5rem)] w-72 sm:right-5 sm:top-5 max-md:fixed max-md:inset-x-2 max-md:bottom-[4.25rem] max-md:top-auto max-md:w-auto max-md:max-h-[55vh]"
            v-on="hexCardEvents"
          />
        </section>

        <!-- World overview, events, scenario -->
        <aside class="order-3 flex min-h-0 flex-col gap-2 md:order-none md:col-start-2 md:row-start-2 md:overflow-y-auto lg:col-start-auto lg:row-start-auto">
          <WorldOverviewCard :key="worldKey" :chunks="chunkGrid" :vitality="stats.avgVitality" :pollution="stats.avgPollution" :day="stats.currentTick" />

          <RecentEventsCard :events="recentEvents" :show-all="showAllEvents" @more="showAllEvents = !showAllEvents" />

          <RestorationCard :name="profile.site.name" :blurb="profile.site.blurb" :scene="siteScene" :stage="profile.siteProgress.stage" :next="nextStageGoal" @sites="showSites = true" />
        </aside>
      </main>

      <ToastList :toasts="toasts" @open="openFromToast" />

      <footer class="nv-dock-band flex min-w-0 flex-shrink-0 items-end">
        <BottomDock class="min-w-0 flex-1" :active="dockTab" @select="onDockSelect" />
      </footer>

    <ShiftModal :show="extinction.triggered" :subtitle="`Year ${currentYear} · Day ${simDays}`" :causes="extinction.causes" @inspect="inspectShift" @continue="acknowledgeShift" />

    <DigestModal :digest="digest" :subtitle="`Year ${currentYear} · Day ${simDays}`" @close="digest = null" @inspect="inspectDigestLine" />

    </div>
    </template>

    <CodexPanel :show="showCodex" :start-tab="codexTab" @close="showCodex = false" />
    <Modal :show="!!lastPhoto" label="Your photo" size="sm" @close="lastPhoto = null">
      <PhotoCard v-if="lastPhoto" :photo="lastPhoto" />
      <div class="mt-2 flex justify-end"><button type="button" class="nv-btn" @click="lastPhoto = null">Close</button></div>
    </Modal>
    <SeedsPanel :show="showSeeds" :pouch="pouch" @close="showSeeds = false" @sow="sowFrom" />
    <SettingsPanel
      :show="showSettings"
      :auto-save="options.autoSave"
      :autosave-days="persist.interval"
      :tick-ms="options.tickMs"
      :saving="isSaving"
      :loading="isLoadingSnapshot"
      :notice="saveNotice"
      :pointers="tutorialStore.enabled"
      @update:auto-save="value => (options.autoSave = value)"
      @update:pointers="tutorialStore.setPointers"
      @save="saveSnapshot"
      @load="loadLatestSnapshot"
      @slower="decreaseSpeed"
      @faster="increaseSpeed"
      @calm="showSettings = false; toggleViewMode()"
      @close="showSettings = false"
    />
    <CollectPanel :show="showCollect" :plants="hexPlants" :tags="hexTags" @close="showCollect = false" @collect="collectFrom" />
    <CrossPanel :show="showCross" :plants="hexPlants" :tags="hexTags" :error="crossError" @close="showCross = false" @cross="crossFrom" />
    <JournalPanel :show="showJournal" :tick="stats.currentTick" @close="showJournal = false" @inspect="inspectFromJournal" />



    <!-- NEW GAMEPLAY MODALS -->

    <!-- Tutorial Welcome Modal -->
    <WelcomeModal
      :show="tutorialStore.showWelcomeModal"
      @close="tutorialStore.dismissWelcome()"
      @start-tutorial="startTutorial"
      @skip="skipTutorial"
    />


    <SiteSelector :show="showSites" @close="showSites = false" @travel="travel" />

    <p v-if="saveNotice" class="nv-skin nv-frame fixed bottom-6 left-6 z-[110] max-w-sm rounded-lg bg-slate-950 px-4 py-3 text-sm text-slate-100 shadow-lg" role="status">{{ saveNotice }}</p>
    </template>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onBeforeUnmount, reactive, ref, computed, watch, type Ref } from "vue";
import {
  SimulationEngine,
  type SimulationConfig,
} from "@/simulation/SimulationEngine";
import { FixedStepLoop } from "@/core/FixedStepLoop";
import { initializeSimulationRuntime } from "@/simulation/rust/SimulationRuntime";
import { SpeciesRegistry, type Season } from "@/simulation/SpeciesRegistry";

// Components
import ChunkGrid from "@/components/simulation/ChunkGrid.vue";
import CodexPanel from "@/components/simulation/CodexPanel.vue";
import JournalPanel from "@/components/simulation/JournalPanel.vue";
import CollectPanel from "@/components/simulation/CollectPanel.vue";
import SeedsPanel from "@/components/simulation/SeedsPanel.vue";
import SettingsPanel from "@/components/simulation/SettingsPanel.vue";
import CrossPanel from "@/components/simulation/CrossPanel.vue";
import PhotoCard from "@/components/simulation/PhotoCard.vue";
import Modal from "@/components/simulation/Modal.vue";
import HexCard, { type HexAction } from "@/components/simulation/HexCard.vue";
import { hexMarks } from "@/game/mapMarks";
import WorldOverviewCard from "@/components/simulation/WorldOverviewCard.vue";
import SiteMasthead from "@/components/simulation/SiteMasthead.vue";
import TimeCard from "@/components/simulation/TimeCard.vue";
import InterventionsCard from "@/components/simulation/InterventionsCard.vue";
import RecentEventsCard from "@/components/simulation/RecentEventsCard.vue";
import RestorationCard from "@/components/simulation/RestorationCard.vue";
import ToastList from "@/components/simulation/ToastList.vue";
import ShiftModal from "@/components/simulation/ShiftModal.vue";
import DigestModal from "@/components/simulation/DigestModal.vue";
import { HOPS } from "@/composables/useFollow";
import { HABITAT_LOOK } from "@/components/simulation/habitatLook";
import type { Goal } from "@/simulation/GoalsSystem";
import type { CodexTab } from "@/game/codex";
import FloatingControls from "@/components/simulation/FloatingControls.vue";
import BottomDock from "@/components/simulation/BottomDock.vue";
import { elevationOf, phOf, siteById, stageNeed, STAGES, surveySite } from "@/game/sites";
import { sampleReadings, trayWords, type Sample } from "@/game/fieldwork";
import { useWatercourses } from "@/composables/useWatercourses";
import { HISTORY, useMapHistory } from "@/composables/useMapHistory";
import { useToasts } from "@/composables/useToasts";
import { useOptions } from "@/composables/useOptions";
import { useWatching } from "@/composables/useWatching";
import { useTimeLapse } from "@/composables/useTimeLapse";
import { useEventFeed } from "@/composables/useEventFeed";
import { animalLabel } from "@/game/watching";
import { habitatFit, pouchOptions, rewardSpecies, REWARD_SEEDS, type PouchOption } from "@/game/seeds";
import { explainShift, type ShiftCause } from "@/game/shift";
import { describeHex, list } from "@/game/hexDescription";
import { speciesInfo } from "@/game/speciesInfo";
import type { Discovery } from "@/game/knowledge";
import { announcements } from "@/game/announce";
import WelcomeModal from "@/components/simulation/WelcomeModal.vue";
import GoalPin from "@/components/simulation/GoalPin.vue";
import GoalsPanel from "@/components/simulation/GoalsPanel.vue";
import { usePointer } from "@/composables/usePointer";
import SiteSelector from "@/components/simulation/SiteSelector.vue";

// Stores and utilities
import { SimDB, type SimSnapshot } from "@/persistence/SimDB";
import { useKnowledgeStore } from "@/stores/knowledgeStore";
import { useInterventionStore } from "@/stores/interventionStore";
import { useGoalsStore } from "@/stores/goalsStore";
import { useTutorialStore } from "@/stores/tutorialStore";
import { useProfileStore } from "@/stores/profileStore";
import type { InterventionType } from "@/simulation/InterventionManager";

const engine: Ref<SimulationEngine | null> = ref(null);
const isInitializing = ref(true);
const initializationError = ref<string | null>(null);
const runtimeError = ref<string | null>(null);
const isSaving = ref(false);
const isLoadingSnapshot = ref(false);
const saveNotice = ref('');
let unmounted = false;
let initializationVersion = 0;

const width = ref(6);
const height = ref(6);
const selected = ref<{ x: number; y: number } | null>(null);

// Year-end seed selection
const currentYear = ref(0);
const yearProgress = ref(0);

const persist = reactive({
  interval: 50,
  lastSavedTick: null as number | null,
});
let db: SimDB | null = null;

const { options, viewMode, applySaved: applySavedOptions, load: loadOptions, toggleView: toggleViewMode, faster: increaseSpeed, slower: decreaseSpeed } = useOptions();

const isRunning = ref(false);
const loop = new FixedStepLoop(updateOnce, {
  stepMs: options.tickMs,
  maxCatchUpSteps: 5,
  onError(error) {
    isRunning.value = false;
    runtimeError.value = error instanceof Error ? error.message : String(error);
    console.error('Simulation update failed:', error);
  },
});

// View mode state (contemplative/analytical)

const stats = reactive({
  seasonName: 'spring',
  simDays: 0,
  currentTick: 0,
  activeChunks: 0,
  totalChunks: 0,
  totalSpecies: 0,
  avgVitality: 0,
  avgPollution: 0,
});

// Stores
const knowledgeStore = useKnowledgeStore();
const interventionStore = useInterventionStore();
const goalsStore = useGoalsStore();
const tutorialStore = useTutorialStore();
const profile = useProfileStore();
const showSites = ref(false);

// An emptied land pauses once with its causes; after Continue it waits for life to return before watching again.
const extinction = reactive({ triggered: false, acknowledged: false, sinceTick: 0, causes: [] as ShiftCause[] });
let extinctionGraceUntilTick = 50;

// Lightweight gameplay state
const gameplay = reactive({
  difficulty: 'normal' as 'easy'|'normal'|'hard',
})

// Chunk inspector state
const selectedChunkForInspection = ref<any>(null);

// The engine is not reactive; this counter tells the view it has changed (a tick, an action, a load).
const viewVersion = ref(0);
/** A new world (founded or loaded): the overview starts its trends afresh. */
const worldKey = ref(0);
const chunkGrid = computed(() => {
  void viewVersion.value;
  if (!engine.value) return [] as any[];
  // The engine refreshes its chunks in place; a fresh view of each (reading through to the chunk) tells the
  // map tiles they changed.
  return Array.from(engine.value.readChunks().values())
    .filter(chunk => chunk.x < width.value && chunk.y < height.value)
    .sort((a, b) => a.y - b.y || a.x - b.x)
    .map(chunk => Object.create(chunk));
});

// The map's memory, scrubbed from the Time card.
const { frames: historyFrames, shown: selectedHistoryIndex, grid: displayChunkGrid, capture: captureHistory, scrub: onScrubHistory, clear: clearHistory } = useMapHistory(chunkGrid);


async function init() {
  const version = ++initializationVersion;
  pause();
  isInitializing.value = true;
  initializationError.value = null;
  runtimeError.value = null;
  try {
    await initializeSimulationRuntime();
    if (unmounted || version !== initializationVersion) return;
    initializeWorld();
    // Continue the current site where it was last saved.
    const snap = db ? await db.loadLatest(profile.currentSite).catch(() => null) : null;
    if (snap && version === initializationVersion) {
      try {
        applySnapshot(snap);
      } catch (error) {
        // A save from an older version the engine can no longer read: start the site afresh.
        console.warn('Saved ecosystem could not be opened:', error);
        initializeWorld();
        // Saved at once, so the fresh site is the latest save and the message comes only this once.
        await saveSnapshot();
        saveNotice.value = `Your saved ${profile.site.name} is from an older version of EcoSim and could not be opened, so the site starts afresh. Your Codex is kept.`;
      }
    }
  } catch (error) {
    initializationError.value = error instanceof Error ? error.message : String(error);
    console.error('Ecosystem initialization failed:', error);
  } finally {
    if (!unmounted && version === initializationVersion) isInitializing.value = false;
  }
}

/** Found the current site fresh, carrying the pouch in if the player arrived from another site. */
function initializeWorld(carriedPouch?: unknown[]) {
  const site = profile.site;
  width.value = options.worldWidth = site.world.width;
  height.value = options.worldHeight = site.world.height;
  const config: SimulationConfig = {
    worldWidth: site.world.width,
    worldHeight: site.world.height,
    chunkSize: 32,
    tickRate: 10,
    masterSeed: site.world.seed,
    maxActiveChunks: site.world.width * site.world.height,
    seasonLengthTicks: 90,
    timePerTickMinutes: 1440,
    site: site.id,
  };
  engine.value = new SimulationEngine(config);
  engine.value.applyScenarioConditions({ biomeStates: site.conditions, elevation: elevationOf(site), ph: phOf(site), establishedSpecies: site.established, initialSpecies: site.established });

  clearHistory();

  // Activate all chunks for EcoSim view
  engine.value.activateAllChunks();

  feed.clear();
  worldKey.value++;
  selectedChunkForInspection.value = null;
  selected.value = null;
  extinctionGraceUntilTick = 50;
  extinction.triggered = extinction.acknowledged = false;
  updateStats();
  if (!db && typeof indexedDB !== "undefined") db = new SimDB();

  // Knowledge belongs to the player and grows across sites; only a first game learns its start without fanfare.
  const firstGame = Object.keys(knowledgeStore.knowledge.species).length === 0;
  knowledgeStore.followWorld(engine.value);
  const found = knowledgeStore.observe(engine.value);
  if (!firstGame) announce(found);

  // Initialize intervention system
  interventionStore.reset();
  interventionStore.initialize(engine.value);
  if (carriedPouch) interventionStore.carryPouch(carriedPouch);
  if (profile.arrive(site.id)) interventionStore.addSeeds(site.starterSeeds);

  // Initialize goals system
  goalsStore.initialize(engine.value, site.id, () => knowledgeStore.summary);
  toTell.value = [];

  // Initialize tutorial system
  tutorialStore.initializeTutorial();


  // Register year-end callback

  // Initialize year progress
  updateYearProgress();
  captureHistory(stats.currentTick);
  loop.setStepMs(options.tickMs);
  loop.setSuspended(document.hidden);
}

/**
 * Goals, scenario and tutorial react to the world the player sees, so they run once per displayed tick rather
 * than inside the engine loop, where reading statistics would pull a full-world snapshot on every tick.
 */
function evaluateProgress(tick: number) {
  const done = goalsStore.evaluate(tick);
  if (done.length) rewardGoals(done.map(goal => goal.title));
  // Lessons done for the first time are told, one at a time, on the pin.
  toTell.value.push(...done.filter(goal => goal.lesson && !tutorialStore.learned.has(goal.id)));
  if (engine.value) reportSite(engine.value);
}

// ---- Goals that teach: the pin tells each new lesson learned, and a ring shows the control the goal needs ----
const toTell = ref<Goal[]>([]);
/** The player did something: note it and check the goals now, not at the next tick (time may be paused). */
function noteAction(action: string) {
  goalsStore.note(action);
  if (engine.value) evaluateProgress(engine.value.getCurrentTick());
}
function tellNext() {
  const told = toTell.value.shift();
  if (told) tutorialStore.markLearned(told.id);
}
usePointer(computed(() => (tutorialStore.enabled && !toTell.value.length ? goalsStore.current?.lesson?.pointAt ?? null : null)));

/** Completed goals each send seed of a plant the site lacks; goals done together make one line. */
function rewardGoals(titles: string[]) {
  const sent = titles.map(giveSeeds).filter((id): id is string => !!id);
  const seeds = sent.length ? `: ${list(sent.map(id => `${REWARD_SEEDS} ${speciesInfo(id).name}`))} seeds arrive` : '';
  notify('icon-plants', `${list(titles)} done${seeds}.`);
}

/** Seeds of a plant the site lacks and would suit, for a stage reached. */
function sendSeeds(reason: string) {
  const species = giveSeeds();
  if (species) notify('icon-plants', `${reason}: ${REWARD_SEEDS} ${speciesInfo(species).name} seeds arrive.`);
}

/** Put seed of a plant the site lacks, favouring what its next stage needs, into the pouch. */
function giveSeeds(): string | null {
  const species = engine.value && rewardSpecies(engine.value.readChunks().values() as any, interventionStore.seeds, stageNeed(profile.siteProgress.stage));
  if (species) interventionStore.addSeeds({ [species]: REWARD_SEEDS });
  return species || null;
}

// The loop may run several ticks in one frame; the view catches up once, after the frame's last tick.
let refreshQueued = false;
function updateOnce() {
  if (!engine.value || runtimeError.value) return;

  // Rust owns the full ecology schedule. Vue only observes the completed tick.
  engine.value.update();
  if (refreshQueued) return;
  refreshQueued = true;
  queueMicrotask(() => {
    refreshQueued = false;
    refreshView();
  });
}

/** Bring the screen, goals, knowledge and history up to the engine's latest tick. */
let refreshedTick = -1;
function refreshView() {
  if (!engine.value) return;
  const tick = engine.value.getCurrentTick();
  // After travelling or loading, time can run backwards: count from the tick before.
  const previous = refreshedTick < tick ? refreshedTick : tick - 1;
  refreshedTick = tick;
  // A multiple of `every` ticks passed since the last refresh (which may be several ticks back).
  const reached = (every: number) => Math.floor(refreshedTick / every) > Math.floor(previous / every);
  announce(knowledgeStore.observe(engine.value));
  readJournal(engine.value);
  evaluateProgress(refreshedTick);
  updateStats();
  feed.readWeather(engine.value);
  if (reached(HISTORY.captureEvery)) captureHistory(stats.currentTick);
  if (options.autoSave && db && reached(Math.max(1, persist.interval))) saveSnapshot();
}

function updateStats() {
  if (!engine.value) return;
  viewVersion.value++;
  const s = engine.value.getStatistics();
  stats.currentTick = s.currentTick;
  stats.activeChunks = s.activeChunks;
  stats.totalChunks = s.totalChunks;
  stats.totalSpecies = s.totalSpecies;
  stats.avgVitality = s.avgVitality;
  stats.avgPollution = s.avgPollution;
  (stats as any).seasonName = s.seasonName;
  (stats as any).seasonProgress = s.seasonProgress;
  (stats as any).dayFraction = s.dayFraction;
  (stats as any).simDays = (s as any).simDays ?? 0;
  
  // Update year progress
  updateYearProgress();

  if (stats.currentTick >= extinctionGraceUntilTick) {
    const hasViableSeeds = Array.from(engine.value.readChunks().values()).some(chunk =>
      chunk.seedBank.some(seed => seed.viability > 0)
    );
    if (stats.totalSpecies <= 0 && !hasViableSeeds) {
      if (!extinction.triggered && !extinction.acknowledged) {
        pause();
        const seasonTicks = (engine.value.getConfig().seasonLengthTicks ?? 90) * 1440 / (engine.value.getConfig().timePerTickMinutes ?? 1440);
        Object.assign(extinction, {
          triggered: true,
          sinceTick: stats.currentTick,
          causes: explainShift(engine.value.getEventJournal().getAllEvents(), stats.currentTick - seasonTicks, id => speciesInfo(id).name),
        });
        pushEvent('The land has emptied: an ecosystem shift.');
      }
    } else {
      extinction.triggered = false;
      extinction.acknowledged = false;
    }
  }
}


function start() {
  if (!engine.value || isInitializing.value || extinction.triggered || runtimeError.value) return;
  loop.start();
  isRunning.value = true;
}

function pause() {
  loop.pause();
  isRunning.value = false;
}

function stepOnce() {
  if (!engine.value || isInitializing.value || extinction.triggered || runtimeError.value) return;
  loop.step();
}

function onSelectChunk(payload: { x: number; y: number }) {
  if (follow.pick(payload)) return;
  selected.value = payload;
  const armed = interventionStore.selectedIntervention;
  // Planting waits for "Plant here" on the hex card, after the player has seen how the seed would fare.
  if (armed && armed !== 'plant') {
    applyIntervention(armed, payload);
    return;
  }
  const chunk = engine.value?.readChunk(payload.x, payload.y);
  if (chunk) {
    selectedChunkForInspection.value = chunk;
  }
}

const INTERVENTION_ICONS: Partial<Record<InterventionType, string>> = { plant: 'icon-plants', collect: 'icon-plants', tag: 'icon-journal', sample: 'icon-moisture', cross: 'icon-modify', irrigate: 'icon-moisture', cleanse: 'icon-clean' };

/** Applies an intervention and says how it went; a caller that shows its own failure can keep the toast back. */
function applyIntervention(type: InterventionType, at: { x: number; y: number }, data?: Record<string, unknown>, toastFailure = true): boolean {
  if (!engine.value) return false;
  const success = interventionStore.executeIntervention({
    chunkId: `chunk_${at.x}_${at.y}`,
    x: 0.5,
    y: 0.5,
    type,
    // The seed shown in the pouch list is the one sown, including the site it came from.
    data: data ?? (type === 'plant' ? { speciesId: interventionStore.selectedPlantSpecies, origin: pouch.value.find(o => o.key === pouchChoice.value)?.origin } : {}),
  });
  if (success || toastFailure) notify(success ? INTERVENTION_ICONS[type] ?? 'icon-leaf' : 'icon-observe', interventionStore.actionMessage);
  if (success) {
    noteAction(type);
    updateStats();
    readJournal(engine.value);
  }
  return success;
}

/** The oldest plant of a species in the selected hex that is not yet tagged, if any. */
function untaggedOf(speciesId: string): string | undefined {
  const tags = engine.value?.getTags() ?? {};
  let oldest: { id: string; age: number } | undefined;
  tooltipChunk.value?.species.forEach((plant: { id: string; speciesId: string; age: number }) => {
    if (plant.speciesId === speciesId && !tags[plant.id] && (!oldest || plant.age > oldest.age)) oldest = plant;
  });
  return oldest?.id;
}

// What the hex card offers per row: species with an untagged plant here, and animals the player can follow.
const taggable = computed(() => (hexStory.value?.plants ?? []).map(plant => plant.id).filter(id => untaggedOf(id)));
const followable = computed(() =>
  (hexStory.value?.animals ?? []).filter(animal => animal.group !== 'bird' && knowledgeStore.knowledge.species[animal.id]).map(animal => animal.id)
);
// Tagged plants and waiting crosses per hex, for the map's markers.
const mapMarks = computed(() => {
  void viewVersion.value;
  const sim = engine.value;
  if (!sim) return {};
  const marks = hexMarks(sim.getTags(), sim.getCrosses(), simDays.value);
  for (const [id, drift] of Object.entries(strandlines.value)) {
    if (drift) marks[id] = { ...(marks[id] ?? { tagged: 0, crossing: false }), strandline: drift };
  }
  return marks;
});

// The hex card's data and handlers, shared by the main and the calm view.
const hexCard = computed(() => {
  const chunk = tooltipChunk.value;
  const story = hexStory.value;
  if (!chunk || !story) return null;
  return {
    story,
    coords: { x: chunk.x, y: chunk.y },
    taggable: taggable.value,
    followable: followable.value,
    sample: hexSample.value,
    traceText: traceText.value,
    strandline: strandlineHere.value,
    beaver: beaverHere.value,
    fungi: fungiHere.value,
    fit: plantFit.value ? { species: speciesInfo(interventionStore.selectedPlantSpecies).name, words: plantFit.value.words } : null,
  };
});
// ---- Watching: photos, listening, fungi, the phenology calendar and following a pollinator ----
const { lastPhoto, takePhoto, listenHere, fungiHere, inspectFungiHere, noteHere, follow, followFlight, startFollow } = useWatching({
  engine,
  hex: () => tooltipChunk.value,
  selected,
  site: () => profile.currentSite,
  day: () => simDays.value % 360,
  year: () => currentYear.value,
  season: () => (stats.seasonName ?? 'autumn').toLowerCase() as Season,
  notify: (...args) => notify(...args),
  announce,
  noted: noteAction,
  pause,
});

const hexCardEvents = { close: clearSelection, act: onHexAction, tag: tagOldest, photo: takePhoto, follow: startFollow };
function onHexAction(action: HexAction) {
  if (action === 'plant') applyToSelected('plant');
  else if (action === 'collect') showCollect.value = true;
  else if (action === 'cross') showCross.value = true;
  else if (action === 'fungi') inspectFungiHere();
  else if (action === 'sample') applyToSelected('sample');
  else if (action === 'listen') listenHere();
  else if (action === 'trace') traceHere();
  else if (action === 'strandline') searchStrandline();
  else if (action === 'beaver' && applyToSelected('beaver') && engine.value) announce(knowledgeStore.sighted('beaver', engine.value.getCurrentTick(), tooltipChunk.value?.id));
  else noteHere();
}

function tagOldest(speciesId: string) {
  const instanceId = untaggedOf(speciesId);
  if (instanceId) applyToSelected('tag', { instanceId });
}

function applyToSelected(type: InterventionType, data?: Record<string, unknown>, toastFailure = true): boolean {
  return !!selected.value && applyIntervention(type, selected.value, data, toastFailure);
}

// Seed collecting and hand pollination, on plants the player picks in the selected hex.
const showCollect = ref(false);
const showCross = ref(false);
const hexPlants = computed(() => {
  // Followed while time runs, so a plant that stops flowering leaves the panel.
  void viewVersion.value;
  const plants: any[] = [];
  // The panels show individuals with their traits and pollen: read the hex in full.
  const id = tooltipChunk.value?.id;
  if ((showCollect.value || showCross.value) && id) engine.value?.readChunksDetailed().get(id)?.species.forEach((plant: any) => plants.push(plant));
  return plants;
});
const hexTags = computed(() => (void viewVersion.value, (showCollect.value || showCross.value) && engine.value ? engine.value.getTags() : {}));
function collectFrom(instanceIds: string[]) {
  showCollect.value = false;
  applyToSelected('collect', { instanceIds });
}
// The panel stays open when the engine refuses the cross, with the reason, so the picks are not lost.
const crossError = ref('');
watch(showCross, () => { crossError.value = ''; });
function crossFrom(data: Record<string, unknown>) {
  if (applyToSelected('cross', data, false)) showCross.value = false;
  else crossError.value = interventionStore.actionMessage;
}

// Handler for tutorial
function startTutorial() {
  tutorialStore.startTutorial();
}

function skipTutorial() {
  tutorialStore.skipTutorial();
}

// Handler for applying intervention from inspector
async function saveSnapshot() {
  if (!engine.value || isSaving.value) return;
  if (!db) {
    saveNotice.value = 'Saving is unavailable in this browser.';
    return;
  }
  isSaving.value = true;
  const tick = engine.value.getCurrentTick();
  try {
    // Store data only: Vue proxies and goal evaluator functions cannot be cloned by IndexedDB.
    const state = JSON.parse(JSON.stringify({
      format: 'ecosim-game-v2',
      engine: engine.value.exportState(),
      knowledge: knowledgeStore.exportState(),
      interventions: interventionStore.exportState(),
      goals: goalsStore.exportState(),
      gameplay: { ...gameplay },
      options: { ...options },
      extinctionGraceUntilTick,
    }));
    const id = await db.saveSnapshot({ siteId: profile.currentSite, createdAt: Date.now(), tick, state });
    profile.save();
    persist.lastSavedTick = tick;
    saveNotice.value = `Ecosystem saved at day ${tick}.`;
    pushEvent(`💾 Saved snapshot #${id} @ tick ${tick}`);
  } catch (error) {
    saveNotice.value = 'The ecosystem could not be saved. Check available browser storage and try again.';
    console.error('Snapshot save failed:', error);
  } finally {
    isSaving.value = false;
  }
}

async function loadLatestSnapshot() {
  if (!engine.value || isLoadingSnapshot.value) return;
  if (!db) {
    saveNotice.value = 'Saved ecosystems are unavailable in this browser.';
    return;
  }
  pause();
  isLoadingSnapshot.value = true;
  try {
    const snap = await db.loadLatest(profile.currentSite);
    if (!snap) {
      saveNotice.value = 'No saved ecosystem yet. Use Save to create one.';
      return;
    }
    applySnapshot(snap);
    saveNotice.value = `Ecosystem loaded at day ${snap.tick}. Press Play when ready.`;
  } catch (error) {
    saveNotice.value = 'The saved ecosystem could not be loaded. Your simulation is paused.';
    console.error('Snapshot load failed:', error);
  } finally {
    isLoadingSnapshot.value = false;
  }
}

/** Replace the world with a saved one of the current site. The Codex is the player's and is not rolled back. */
function applySnapshot(snap: SimSnapshot) {
  if (!engine.value) return;
  const legacy = snap.state?.format !== 'ecosim-game-v2';
  const state = snap.state;
  engine.value.importState(legacy ? state : state.engine);
  knowledgeStore.followWorld(engine.value);
  if (legacy) {
    interventionStore.reset();
    interventionStore.initialize(engine.value);
    goalsStore.initialize(engine.value, profile.site.id, () => knowledgeStore.summary);
  } else {
    interventionStore.importState(state.interventions);
    goalsStore.initialize(engine.value, profile.site.id, () => knowledgeStore.summary);
    goalsStore.importState(state.goals);
    Object.assign(gameplay, state.gameplay);
    applySavedOptions(state.options);
  }
  const config = engine.value.getConfig();
  width.value = options.worldWidth = config.worldWidth;
  height.value = options.worldHeight = config.worldHeight;
  extinctionGraceUntilTick = legacy ? engine.value.getCurrentTick() + 50 : state.extinctionGraceUntilTick;
  extinction.triggered = extinction.acknowledged = false;
  runtimeError.value = null;
  selectedChunkForInspection.value = null;
  selected.value = null;
  clearHistory();
  feed.clear();
  worldKey.value++;
  updateStats();
  captureHistory(stats.currentTick);
  pushEvent(`📥 Loaded snapshot #${snap.id} @ tick ${snap.tick}`);
}

/** Move to another site: save this one, carry the pouch, and resume the target where it was left or found it. */
async function travel(siteId: string) {
  if (!engine.value || siteId === profile.currentSite) return;
  showSites.value = false;
  pause();
  await saveSnapshot();
  const pouch = engine.value.exportPouch();
  profile.currentSite = siteId;
  const snap = db ? await db.loadLatest(siteId) : null;
  if (snap) {
    applySnapshot(snap);
    interventionStore.carryPouch(pouch);
    profile.arrive(siteId);
  } else {
    initializeWorld(pouch);
  }
  // Saved on arrival too, so the site's latest save holds the pouch the player carried in.
  await saveSnapshot();
  notify('icon-observe', `You arrive at ${profile.site.name}.`);
}



/** Survey the site each displayed tick and tell the player when it reaches a stage. */
function reportSite(sim: SimulationEngine) {
  const config = sim.getConfig();
  const seasonIndex = Math.floor(sim.getCurrentTick() * (config.timePerTickMinutes ?? 1440) / 1440 / (config.seasonLengthTicks ?? 90));
  const season = (['spring', 'summer', 'autumn', 'winter'] as const)[seasonIndex % 4];
  announce(knowledgeStore.investigate(profile.currentSite, { season, chunks: sim.readChunks().values() }, sim.getCurrentTick()));
  const news = profile.update(surveySite(sim.readChunks().values()), seasonIndex);
  if (!news.reached) return;
  const text = news.restored ? `${profile.site.name} is restored.` : `${profile.site.name} has reached a new stage: ${news.reached}.`;
  notify('icon-diversity', text);
  pushEvent(text);
  if (!news.restored) sendSeeds(`For ${news.reached}`);
  if (news.unlocked) notify('icon-observe', `${siteById(news.unlocked)?.name} is open to you.`);
  profile.save();
}

const nextStageGoal = computed(() => {
  const stage = STAGES[profile.siteProgress.stage + 1];
  const sim = engine.value;
  if (!stage || !sim) return null;
  void stats.currentTick; // re-evaluate as the world changes
  return stage.goal(surveySite(sim.readChunks().values()), profile.site.targets, profile.siteProgress);
});

// Year-end seed selection functions
function updateYearProgress() {
  if (engine.value?.getCurrentYear && engine.value?.getYearProgress) {
    currentYear.value = engine.value.getCurrentYear();
    yearProgress.value = engine.value.getYearProgress();
  }
}

function toggleRunState() {
  if (isRunning.value) {
    pause();
  } else {
    start();
  }
}




// ---- Nouveau UI state ----
const dockTab = ref('overview');
const showSeeds = ref(false);
const showSettings = ref(false);
/** Sow from the Seeds panel: choose that line of the pouch and arm Plant. */
function sowFrom(line: PouchOption) {
  pouchChoice.value = line.key;
  interventionStore.selectIntervention('plant');
  showSeeds.value = false;
  notify('icon-plants', `Choose a hex to sow ${line.label.split(' ×')[0]}.`);
}
const showAllEvents = ref(false);
const { toasts, notify } = useToasts();
const feed = useEventFeed({
  now: () => stats.currentTick,
  notify,
  announce,
  sawFelling: (plant, tick, chunkId) => knowledgeStore.witnessed('beaver', plant, tick, chunkId),
  showAll: showAllEvents,
});
const { push: pushEvent, read: readJournal, recent: recentEvents } = feed;

const seasonIndex = computed(() =>
  Math.max(0, ['spring', 'summer', 'autumn', 'winter'].indexOf(String((stats as any).seasonName ?? 'spring').toLowerCase()))
);
const seasonLabel = computed(() => {
  const raw = String((stats as any).seasonName ?? 'Spring');
  return raw.charAt(0).toUpperCase() + raw.slice(1);
});
const simDays = computed(() => Math.floor((stats as any).simDays ?? stats.currentTick));

// ---- Codex and discoveries ----
const showCodex = ref(false);
const showJournal = ref(false);
function inspectFromJournal(chunkId: string) {
  showJournal.value = false;
  inspectDigestLine(chunkId);
}
const codexTab = ref<CodexTab>('plant');
function openCodex(tab: CodexTab) {
  codexTab.value = tab;
  showCodex.value = true;
}


function openFromToast(opens: CodexTab | 'journal') {
  if (opens === 'journal') showJournal.value = true;
  else openCodex(opens);
}

function announce(found: Discovery[]) {
  for (const line of announcements(found)) notify(line.icon, line.text, line.opens);
  if (found.some(d => d.kind === 'mystery' && d.solved)) profile.save();
}

// ---- Advancing time: a week or a season as a time-lapse, then a digest ----
const { advancing, digest, timeBlocked, advanceTime, inspectDigestLine } = useTimeLapse({
  engine: () => engine.value,
  halted: () => extinction.triggered || !!runtimeError.value,
  failed: () => !!runtimeError.value,
  pause,
  refresh: () => refreshView(),
  days: () => stats.simDays,
  season: () => stats.seasonName,
  seasonLabel: () => seasonLabel.value,
  animalName: id => animalLabel(id, knowledgeStore.knowledge),
  inspect: place => onSelectChunk(place),
});

function acknowledgeShift() {
  extinction.triggered = false;
  extinction.acknowledged = true;
}

function inspectShift(chunkId: string) {
  acknowledgeShift();
  inspectDigestLine(chunkId);
}







function toggleIntervention(type: 'plant' | 'irrigate' | 'cleanse') {
  interventionStore.selectIntervention(interventionStore.selectedIntervention === type ? null : type);
}

function onDockSelect(key: string) {
  dockTab.value = key;
  if (key === 'overview') options.vizMode = 'rgb';
  else if (key === 'species') openCodex('plant');
  else if (key === 'journal') showJournal.value = true;
  else if (key === 'seeds') showSeeds.value = true;
  else if (key === 'sites') showSites.value = true;
  else if (key === 'settings') showSettings.value = true;
}



const siteScene = computed(() => HABITAT_LOOK[profile.site.habitat].scene);



// A fresh view of the selected hex each time the world changes, so everything read from it follows.
const tooltipChunk = computed(() => {
  void viewVersion.value;
  return selectedChunkForInspection.value ? (Object.create(selectedChunkForInspection.value) as any) : null;
});
// The hex as the player knows it: animals by name only once seen or heard.
const hexStory = computed(() => {
  if (!tooltipChunk.value) return null;
  return describeHex(tooltipChunk.value, id => {
    const info = speciesInfo(id);
    return info.animal ? { ...info, name: animalLabel(id, knowledgeStore.knowledge) } : info;
  });
});

// Fieldwork in the selected hex: its latest sample, and the path of a traced marker.
const hexSample = computed(() => {
  const chunk = tooltipChunk.value;
  const sample: Sample | undefined = chunk?.sample;
  if (!sample) return null;
  const { rows, changed } = sampleReadings(sample, chunk.biomeState ?? {});
  const dayTicks = 1440 / (engine.value?.getConfig().timePerTickMinutes ?? 1440);
  return {
    day: Math.floor(sample.tick / dayTicks),
    rows,
    changed,
    tray: trayWords(sample, stats.currentTick, id => speciesInfo(id).name, dayTicks),
  };
});
// ---- Water: traces, charted courses and their strandlines ----
const { trace, traceText, courses, strandlines, strandlineHere, beaverHere, traceHere, searchStrandline } = useWatercourses({
  hexes: () => (void viewVersion.value, [...(engine.value?.readChunks().values() ?? [])] as any[]),
  selected,
  terrain: () => profile.site.world.terrain,
  pouch: () => interventionStore.seeds,
  apply: (type, data) => applyToSelected(type, data),
});

const pouch = computed(() =>
  pouchOptions(interventionStore.pouchByOrigin, id => knowledgeStore.knowledge.names[id] ?? speciesInfo(id).name, id => siteById(id)?.name ?? id)
);
// The chosen line of the pouch: a species, and the site its seed came from when the pouch holds several.
const pouchChoice = computed({
  get: () => pouch.value.find(o => o.speciesId === interventionStore.selectedPlantSpecies && o.origin === interventionStore.selectedPlantOrigin)?.key
    ?? pouch.value.find(o => o.speciesId === interventionStore.selectedPlantSpecies)?.key,
  set: key => {
    const option = pouch.value.find(o => o.key === key);
    if (!option) return;
    interventionStore.selectedPlantSpecies = option.speciesId;
    interventionStore.selectedPlantOrigin = option.origin;
  },
});
// With Plant armed, the selected hex says how the chosen seed would fare before anything is spent.
const plantFit = computed(() => {
  const species = SpeciesRegistry.getInstance().getSpecies(interventionStore.selectedPlantSpecies);
  return interventionStore.selectedIntervention === 'plant' && species && tooltipChunk.value ? habitatFit(species, tooltipChunk.value) : null;
});

function clearSelection() {
  selected.value = null;
  selectedChunkForInspection.value = null;
}



async function restart() {
  pause();
  width.value = options.worldWidth;
  height.value = options.worldHeight;
  await init();
}




watch(() => options.tickMs, value => loop.setStepMs(value), { flush: 'sync' });

function onVisibilityChange() {
  loop.setSuspended(document.hidden);
}


// Expose methods for parent components
defineExpose({
  getSimulationStats: () => ({
    currentTick: stats.currentTick,
    activeChunks: stats.activeChunks,
    totalChunks: stats.totalChunks,
    totalSpecies: stats.totalSpecies,
    avgVitality: stats.avgVitality,
    avgPollution: stats.avgPollution,
    biodiversity: stats.totalSpecies / Math.max(1, stats.activeChunks),
    ecosystemHealth: Math.max(0, stats.avgVitality - stats.avgPollution)
  }),
  getEngine: () => engine.value,
  step: stepOnce,
  pause,
  play: start,
  executeIntervention: (intervention: any) => engine.value?.executeIntervention(intervention)
});

onMounted(() => {
  loadOptions();
  profile.load();
  // Ensure grid reflects saved/current world size before creating engine
  width.value = options.worldWidth;
  height.value = options.worldHeight;
  document.addEventListener('visibilitychange', onVisibilityChange);
  void init();
});

onBeforeUnmount(() => {
  unmounted = true;
  initializationVersion += 1;
  pause();
  document.removeEventListener('visibilitychange', onVisibilityChange);
});
</script>

<style scoped>
.contemplative-canvas {
  background: linear-gradient(to bottom, #2c3e50 0%, #4a5568 50%, #6b7280 100%);
  transition: background 1200ms ease;
}

/* Smooth view mode transitions */
.fade-enter-active,
.fade-leave-active {
  transition: opacity 600ms ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
