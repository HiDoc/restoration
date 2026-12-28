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
    <template v-if="viewMode === 'contemplative'">
      <FloatingControls
        :is-running="isRunning"
        :season-name="stats.seasonName ?? 'Season'"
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
      <main class="flex-1 flex items-center justify-center overflow-hidden contemplative-canvas">
        <ChunkGrid
          :chunk-grid="displayChunkGrid"
          :width="width"
          :viz-mode="'rgb'"
          :selected="selected"
          :season-name="stats.seasonName ?? 'Season'"
          :contemplative="true"
          @select="onSelectChunk"
        />
        <HexCard v-if="hexCard" v-bind="hexCard" class="fixed right-4 top-24 z-20 max-h-[calc(100vh-8rem)] w-72" v-on="hexCardEvents" />
      </main>
    </template>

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
              :viz-mode="options.vizMode"
              :selected="selected"
              :trace="trace"
              :courses="courses"
              :flight="followFlight"
              :marks="mapMarks"
              :season-name="stats.seasonName ?? 'Spring'"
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
          <RestorationCard :name="profile.site.name" :blurb="profile.site.blurb" :scene="siteScene" :stage="profile.siteProgress.stage" :next="nextStageGoal" :lacks="lacking" @sites="showSites = true" />
        </aside>
      </main>

      <ToastList :toasts="toasts" @open="openFromToast" />

      <footer class="nv-dock-band flex min-w-0 flex-shrink-0 items-end">
        <BottomDock class="min-w-0 flex-1" :active="dockTab" @select="onDockSelect" />
      </footer>

    <ShiftModal :show="extinction.triggered" :subtitle="`Year ${currentYear} · Day ${simDays}`" :causes="extinction.causes" @inspect="inspectShift" @continue="shifts.acknowledge()" />
    <DigestModal :digest="digest ?? ending" :subtitle="`Year ${currentYear} · Day ${simDays}`" @close="digest ? (digest = null) : (ending = null)" @inspect="inspectDigestLine" />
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
    <WelcomeModal
      :show="tutorialStore.showWelcomeModal"
      @close="tutorialStore.dismissWelcome()"
      @start-tutorial="tutorialStore.startTutorial()"
      @skip="tutorialStore.skipTutorial()"
    />
    <SiteSelector :show="showSites" @close="showSites = false" @travel="travel" />

    <p v-if="saveNotice" class="nv-skin nv-frame fixed bottom-6 left-6 z-[110] max-w-sm rounded-lg bg-slate-950 px-4 py-3 text-sm text-slate-100 shadow-lg" role="status">{{ saveNotice }}</p>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Season } from "@/simulation/SpeciesRegistry";
import type { InterventionType } from "@/simulation/InterventionManager";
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
import WorldOverviewCard from "@/components/simulation/WorldOverviewCard.vue";
import SiteMasthead from "@/components/simulation/SiteMasthead.vue";
import TimeCard from "@/components/simulation/TimeCard.vue";
import InterventionsCard from "@/components/simulation/InterventionsCard.vue";
import RecentEventsCard from "@/components/simulation/RecentEventsCard.vue";
import RestorationCard from "@/components/simulation/RestorationCard.vue";
import ToastList from "@/components/simulation/ToastList.vue";
import ShiftModal from "@/components/simulation/ShiftModal.vue";
import DigestModal from "@/components/simulation/DigestModal.vue";
import FloatingControls from "@/components/simulation/FloatingControls.vue";
import BottomDock from "@/components/simulation/BottomDock.vue";
import WelcomeModal from "@/components/simulation/WelcomeModal.vue";
import GoalPin from "@/components/simulation/GoalPin.vue";
import GoalsPanel from "@/components/simulation/GoalsPanel.vue";
import SiteSelector from "@/components/simulation/SiteSelector.vue";
import { HABITAT_LOOK } from "@/components/simulation/habitatLook";
import { HOPS } from "@/composables/useFollow";
import { useSimulation } from "@/composables/useSimulation";
import { useShift } from "@/composables/useShift";
import { useSiteSession } from "@/composables/useSiteSession";
import { useProgress } from "@/composables/useProgress";
import { useHexSelection } from "@/composables/useHexSelection";
import { useWatercourses } from "@/composables/useWatercourses";
import { HISTORY, useMapHistory } from "@/composables/useMapHistory";
import { useToasts } from "@/composables/useToasts";
import { useOptions } from "@/composables/useOptions";
import { useWatching } from "@/composables/useWatching";
import { useTimeLapse } from "@/composables/useTimeLapse";
import { useEventFeed } from "@/composables/useEventFeed";
import { usePouch } from "@/composables/usePouch";
import { hexMarks } from "@/game/mapMarks";
import { animalLabel } from "@/game/watching";
import type { PouchOption } from "@/game/seeds";
import { speciesInfo } from "@/game/speciesInfo";
import type { Discovery } from "@/game/knowledge";
import { announcements } from "@/game/announce";
import type { CodexTab } from "@/game/codex";
import { useKnowledgeStore } from "@/stores/knowledgeStore";
import { useInterventionStore } from "@/stores/interventionStore";
import { useGoalsStore } from "@/stores/goalsStore";
import { useTutorialStore } from "@/stores/tutorialStore";
import { useProfileStore } from "@/stores/profileStore";

const knowledgeStore = useKnowledgeStore();
const interventionStore = useInterventionStore();
const goalsStore = useGoalsStore();
const tutorialStore = useTutorialStore();
const profile = useProfileStore();

const settings = useOptions();
const { options, viewMode, toggleView: toggleViewMode, faster: increaseSpeed, slower: decreaseSpeed } = settings;
const { toasts, notify, reward } = useToasts();
const showAllEvents = ref(false);
const feed = useEventFeed({
  now: () => stats.currentTick,
  notify,
  announce,
  sawFelling: (plant, tick, chunkId) => knowledgeStore.witnessed('beaver', plant, tick, chunkId),
  showAll: showAllEvents,
});
const { push: pushEvent, read: readJournal, recent: recentEvents } = feed;

function announce(found: Discovery[]) {
  for (const line of announcements(found)) notify(line.icon, line.text, line.opens);
  if (found.some(d => d.kind === 'mystery' && d.solved)) profile.save();
}

// ---- The running world ----
const shifts = useShift({ pause: () => pause(), push: pushEvent });
const extinction = shifts.shift;
const sim = useSimulation({
  stepMs: options.tickMs,
  halted: () => extinction.triggered,
  refresh: () => refreshView(),
  measured: engine => shifts.check(engine, stats.currentTick, stats.totalSpecies),
});
const { engine, isInitializing, runtimeError, isRunning, width, stats, currentYear, yearProgress, viewVersion, chunkGrid, updateStats, pause, stepOnce, toggleRunState, seasonIndex, seasonLabel, simDays } = sim;
/** A new world (founded or loaded): the overview starts its trends afresh. */
const worldKey = ref(0);

// The map's memory, scrubbed from the Time card.
const { frames: historyFrames, shown: selectedHistoryIndex, grid: displayChunkGrid, capture: captureHistory, scrub: onScrubHistory, clear: clearHistory } = useMapHistory(chunkGrid);

const progress = useProgress({ engine, tick: () => stats.currentTick, reward, announce, push: pushEvent });
const { toTell, ending, noteAction, tellNext, nextStageGoal, lacking, worst } = progress;

const session = useSiteSession({
  sim,
  options: settings,
  shift: shifts,
  opened: founded => {
    clearHistory();
    feed.clear();
    worldKey.value++;
    hexes.clear();
    if (founded) toTell.value = [];
    captureHistory(stats.currentTick);
  },
  notify,
  announce,
  push: pushEvent,
});
const { initializationError, isSaving, isLoadingSnapshot, saveNotice, persist, init, saveSnapshot, loadLatestSnapshot } = session;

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
  progress.evaluate(refreshedTick);
  updateStats();
  feed.readWeather(engine.value);
  if (reached(HISTORY.captureEvery)) captureHistory(stats.currentTick);
  if (options.autoSave && session.canAutoSave() && reached(Math.max(1, persist.interval))) saveSnapshot();
}

async function restart() {
  pause();
  await init();
}

// ---- The selected hex and what the player does there ----
const INTERVENTION_ICONS: Partial<Record<InterventionType, string>> = { plant: 'icon-plants', collect: 'icon-plants', tag: 'icon-journal', sample: 'icon-moisture', cross: 'icon-modify', coppice: 'icon-modify', hay_cut: 'icon-modify', nest_box: 'icon-modify', irrigate: 'icon-moisture', cleanse: 'icon-clean' };

/** Applies an intervention and says how it went; a caller that shows its own failure can keep the toast back. */
function applyIntervention(type: InterventionType, at: { x: number; y: number }, data?: Record<string, unknown>, toastFailure = true): boolean {
  if (!engine.value) return false;
  const success = interventionStore.executeIntervention({
    chunkId: `chunk_${at.x}_${at.y}`,
    x: 0.5,
    y: 0.5,
    type,
    // The seed shown in the pouch list is the one sown, including the site it came from.
    data: data ?? (type === 'plant' ? { speciesId: interventionStore.selectedPlantSpecies, origin: pouchOrigin() } : {}),
  });
  if (success || toastFailure) notify(success ? INTERVENTION_ICONS[type] ?? 'icon-leaf' : 'icon-observe', interventionStore.actionMessage);
  if (success) {
    noteAction(type);
    updateStats();
    readJournal(engine.value);
  }
  return success;
}

const hexes = useHexSelection({ engine, viewVersion, tick: () => stats.currentTick, apply: applyIntervention });
const { selected, hex: tooltipChunk, showCollect, showCross, plants: hexPlants, tags: hexTags, crossError, collectFrom, crossFrom, applyHere } = hexes;

function onSelectChunk(place: { x: number; y: number }) {
  if (follow.pick(place)) return;
  const armed = interventionStore.selectedIntervention;
  // Planting waits for "Plant here" on the hex card, after the player has seen how the seed would fare.
  if (armed && armed !== 'plant') {
    selected.value = place;
    applyIntervention(armed, place);
    return;
  }
  hexes.select(place);
}

// ---- Watching: photos, listening, fungi, the phenology calendar and following a pollinator ----
const { lastPhoto, takePhoto, listenHere, trapHere, fungiHere, inspectFungiHere, noteHere, follow, followFlight, startFollow } = useWatching({
  engine,
  hex: () => tooltipChunk.value,
  selected,
  site: () => profile.currentSite,
  day: () => simDays.value % 360,
  year: () => currentYear.value,
  season: () => (stats.seasonName ?? 'autumn').toLowerCase() as Season,
  notify,
  announce,
  noted: noteAction,
  pause,
});

// ---- Water: traces, charted courses and their strandlines ----
const { trace, traceText, courses, strandlines, strandlineHere, beaverHere, traceHere, searchStrandline } = useWatercourses({
  hexes: () => (void viewVersion.value, [...(engine.value?.readChunks().values() ?? [])] as any[]),
  selected,
  terrain: () => profile.site.world.terrain,
  pouch: () => interventionStore.seeds,
  apply: (type, data) => applyHere(type, data),
});

// Tagged plants, waiting crosses and strandlines per hex, for the map's markers.
const mapMarks = computed(() => {
  void viewVersion.value;
  if (!engine.value) return {};
  // Trouble is about today, so the map's memory is shown without it.
  const marks = hexMarks(engine.value.getTags(), engine.value.getCrosses(), simDays.value, selectedHistoryIndex.value === -1 ? worst.value : undefined);
  for (const [id, drift] of Object.entries(strandlines.value)) {
    if (drift) marks[id] = { ...(marks[id] ?? { tagged: 0, crossing: false }), strandline: drift };
  }
  return marks;
});

// The hex card's data and handlers, shared by the main and the calm view.
const hexCard = computed(() => {
  const chunk = tooltipChunk.value;
  const story = hexes.story.value;
  if (!chunk || !story) return null;
  const fit = hexes.plantFit.value;
  return {
    story,
    trouble: mapMarks.value[chunk.id]?.trouble,
    coords: { x: chunk.x, y: chunk.y },
    taggable: hexes.taggable.value,
    followable: hexes.followable.value,
    sample: hexes.sample.value,
    traceText: traceText.value,
    strandline: strandlineHere.value,
    beaver: beaverHere.value,
    fungi: fungiHere.value,
    fit: fit ? { species: speciesInfo(interventionStore.selectedPlantSpecies).name, words: fit.words } : null,
  };
});
const hexCardEvents = { close: hexes.clear, act: onHexAction, tag: hexes.tagOldest, photo: takePhoto, follow: startFollow };
function onHexAction(action: HexAction) {
  if (action === 'plant') applyHere('plant');
  else if (action === 'collect') showCollect.value = true;
  else if (action === 'cross') showCross.value = true;
  else if (action === 'fungi') inspectFungiHere();
  else if (action === 'sample' || action === 'coppice' || action === 'hay_cut' || action === 'nest_box') applyHere(action);
  else if (action === 'listen') listenHere();
  else if (action === 'moth_trap') trapHere();
  else if (action === 'trace') traceHere();
  else if (action === 'strandline') searchStrandline();
  else if (action === 'beaver' && applyHere('beaver') && engine.value) announce(knowledgeStore.sighted('beaver', engine.value.getCurrentTick(), tooltipChunk.value?.id));
  else noteHere();
}

// ---- The pouch ----
const { pouch, choice: pouchChoice, origin: pouchOrigin, sow, toggle: toggleIntervention } = usePouch();
/** Sow from the Seeds panel. */
function sowFrom(line: PouchOption) {
  sow(line);
  showSeeds.value = false;
  notify('icon-plants', `Choose a hex to sow ${line.label.split(' ×')[0]}.`);
}

// ---- Advancing time: a week or a season as a time-lapse, then a digest ----
const { advancing, digest, timeBlocked, advanceTime, inspectDigestLine } = useTimeLapse({
  engine: () => engine.value,
  halted: () => extinction.triggered || !!runtimeError.value,
  failed: () => !!runtimeError.value,
  pause,
  refresh: refreshView,
  days: () => stats.simDays,
  season: () => stats.seasonName,
  seasonLabel: () => seasonLabel.value,
  animalName: id => animalLabel(id, knowledgeStore.knowledge),
  inspect: onSelectChunk,
});
function inspectShift(chunkId: string) {
  shifts.acknowledge();
  inspectDigestLine(chunkId);
}

// ---- Panels: the dock, the Codex, the journal, seeds, sites and settings ----
const dockTab = ref('overview');
const showSeeds = ref(false);
const showSettings = ref(false);
const showSites = ref(false);
const showCodex = ref(false);
const showJournal = ref(false);
const codexTab = ref<CodexTab>('plant');
function openCodex(tab: CodexTab) {
  codexTab.value = tab;
  showCodex.value = true;
}
function openFromToast(opens: CodexTab | 'journal') {
  if (opens === 'journal') showJournal.value = true;
  else openCodex(opens);
}
function inspectFromJournal(chunkId: string) {
  showJournal.value = false;
  inspectDigestLine(chunkId);
}
function travel(siteId: string) {
  showSites.value = false;
  void session.travel(siteId);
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

watch(() => options.tickMs, value => sim.loop.setStepMs(value), { flush: 'sync' });
const onVisibilityChange = () => sim.loop.setSuspended(document.hidden);

onMounted(() => {
  settings.load();
  profile.load();
  document.addEventListener('visibilitychange', onVisibilityChange);
  void init();
});

onBeforeUnmount(() => {
  session.abandon();
  pause();
  document.removeEventListener('visibilitychange', onVisibilityChange);
});
</script>

<style scoped>
.contemplative-canvas {
  background: linear-gradient(to bottom, #2c3e50 0%, #4a5568 50%, #6b7280 100%);
  transition: background 1200ms ease;
}
</style>
