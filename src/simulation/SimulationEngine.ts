/**
 * Main simulation engine orchestrating all systems
 */

import { RNGManager } from './SeededRNG';
import { EventJournal, EventType } from '@/simulation/EventJournal';
import { WorldChunk } from './WorldChunk';
import { FAUNA, FUNGI, validateConfig, type PlayerIntervention, type SimulationConfig } from './engineConfig';
import { readSave } from './engineSave';
import { summarize } from './engineStatistics';

export type { PlayerIntervention, SimulationConfig } from './engineConfig';
import { applyGround, centreChunks, establishPlants, grassBaseline, seedArea, varyGround, type ScenarioConditions, type SeedOptions } from './worldSetup';
import { SpeciesRegistry } from './SpeciesRegistry';
import { markRaw } from 'vue';
import { RustSimulationRuntime, encodeSimulationState, type RuntimeResponse, type RuntimeSnapshot } from './rust/SimulationRuntime';
import { InterventionManager } from './InterventionManager';
import type { Tag } from '@/game/journal';
import type { Baseline } from '@/game/traits';
import type { Cross } from '@/game/notebook';

export class SimulationEngine {
  private config: SimulationConfig;
  private rngManager: RNGManager;
  private eventJournal: EventJournal;
  private runtime: RustSimulationRuntime;
  private runtimeSnapshot?: RuntimeSnapshot;
  // Rust owns the world; `projection` mirrors it as WorldChunks. Refreshing the mirror is a full-world JSON
  // copy, so it happens lazily on read, except while callers hold mutable chunks (see grantMutableAccess).
  private projection: Map<string, WorldChunk> = new Map();
  private projectionStale = false;
  /** Whether the projection holds every plant in full, or only the per-tick summary. */
  private projectionDetailed = true;
  private projectionEdited = false;
  private mutableAccess = false;
  private projectionSignature = '';
  private runtimeMinutes = 1440;

  // Intervention management (for player actions with costs/cooldowns)
  public interventionManager?: InterventionManager;

  // Seeding controls for center area
  private readonly centerSeedAreaRadius: number = 1; // 3x3 chunks
  private readonly centerSeedsPerChunk: number = 3;
  
  // World state
  private activeChunks: Set<string> = new Set();
  
  // Timing
  private currentTick: number = 0;
  // Simulated time accumulator in days
  private simTimeDays: number = 0;
  private timePerTickMinutes: number = 1440;
  private yearLengthDays: number;
  private tickCallbacks: Array<(tick: number) => void> = [];

  /** The projection as of the latest Rust tick. */
  private get chunks(): Map<string, WorldChunk> {
    this.refreshProjection();
    return this.projection;
  }

  /**
   * Bring the projection up to the latest tick. The per-tick read is a summary (no plant places, pollen or
   * genetics, most of a plant's size); `detail` asks for every plant in full.
   */
  private refreshProjection(detail = false): void {
    if (!this.projectionStale && (this.projectionDetailed || !detail)) return;
    this.applyRuntimeResponse(this.runtime.request({ op: 'snapshot', detail }));
    this.projectionDetailed = detail;
  }

  private chunkAt(x: number, y: number): WorldChunk | null {
    return this.chunks.get(`chunk_${x}_${y}`) ?? null;
  }

  /**
   * Callers of the mutable accessors may edit chunks in place (the legacy editing API). From then on the engine
   * refreshes the projection every tick and diffs it for edits, a full-world copy per tick. Read-only callers
   * use readChunk/readChunks, which keep ticks cheap.
   */
  private grantMutableAccess(): void {
    if (this.mutableAccess) return;
    this.mutableAccess = true;
    this.projectionSignature = this.signature();
  }

  private signature(): string {
    return encodeSimulationState(Array.from(this.chunks.values(), chunk => chunk.exportState()));
  }

  constructor(config: SimulationConfig) {
    // The engine lives outside Vue's reactivity: tracking every read and write of a tick through proxies costs
    // as much as the tick. The view pulls from it after each tick instead (see `viewVersion` there).
    markRaw(this);
    this.config = { ...config };
    validateConfig(this.config);
    this.runtime = markRaw(new RustSimulationRuntime());
    // Default: 1 season = 90 days (quarter year)
    if (!this.config.seasonLengthTicks) this.config.seasonLengthTicks = 90;
    // Time per tick (minutes); default 1 day
    this.timePerTickMinutes = this.config.timePerTickMinutes ?? 1440;
    this.yearLengthDays = (this.config.seasonLengthTicks ?? 90) * 4;
    
    // Initialize core systems
    this.rngManager = RNGManager.create(config.masterSeed);
    this.eventJournal = new EventJournal(() => this.currentTick);

    // Initialize world chunks
    this.initializeWorld();
    this.initializeRuntime();
    
    this.eventJournal.recordEvent(EventType.SIM_START, {
      config: this.config,
      timestamp: this.currentTick
    });
  }

  /** Initialize world chunks */
  private initializeWorld(): void {
    const worldRNG = this.rngManager.getRNG('world_generation');
    
    for (let x = 0; x < this.config.worldWidth; x++) {
      for (let y = 0; y < this.config.worldHeight; y++) {
        const chunkSeed = worldRNG.nextInt(0, 0xFFFFFFFF);
        const chunk = new WorldChunk(x, y, chunkSeed);
        
        varyGround(chunk, worldRNG, this.config.worldWidth, this.config.worldHeight);
        
        this.chunks.set(chunk.id, chunk);
        // Provide neighbor access hook for seeding between chunks
        (chunk as any).__getChunk = (cx: number, cy: number) => this.chunkAt(cx, cy);
        // Provide event emission hook for systems operating on chunks
        (chunk as any).__emitEvent = (type: EventType, data: any) => {
          this.eventJournal.recordEvent(type, data, chunk.id)
        }
      }
    }

    // The site opens on a patch of Common Grass in the centre.
    this.projectionEdited = true;
    grassBaseline(this.chunks, this.centre(), domain => this.rngManager.getRNG(domain));

    // Place initial seeds in 3x3 area centered at world start
    this.seedCenterArea('common_grass', { clearExistingSpeciesSeeds: true, maturityTicks: 2, viability: 0.95, seedsPerChunk: this.centerSeedsPerChunk });
  }

  /** Get current simulation year */
  getCurrentYear(): number {
    const yearLen = this.yearLengthDays > 0 ? this.yearLengthDays : 365
    return Math.floor(this.simTimeDays / yearLen);
  }

  /** Get progress through current year (0-1) */
  getYearProgress(): number {
    const yearLen = this.yearLengthDays > 0 ? this.yearLengthDays : 365
    return (this.simTimeDays % yearLen) / yearLen;
  }

  /** Reset the simulation */
  reset(): void {
    this.currentTick = 0;
    this.simTimeDays = 0;
    this.projectionStale = false;
    this.projectionEdited = false;
    this.chunks.clear();
    this.activeChunks.clear();
    this.eventJournal.clear();
    this.rngManager = RNGManager.create(this.config.masterSeed);
    // Keep store references alive while resetting their gameplay state.
    if (this.interventionManager) {
      const previous = this.interventionManager.exportState();
      this.interventionManager.importState({ ...previous, usageHistory: [], lastUsedTick: [] });
    }
    this.initializeWorld();
    this.initializeRuntime();
    this.eventJournal.recordEvent(EventType.SIM_START, { config: this.config, timestamp: 0 });
  }

  /** Main simulation update loop */
  update(): void {
    if (this.activeChunks.size === 0) this.activateAllChunks();
    // Legacy editor/scenario APIs may mutate projections between ticks. Import those
    // edits explicitly, without advancing RNG, before the authoritative ECS step.
    this.syncRuntime();
    this.applyRuntimeResponse(this.runtime.request({ op: 'step', ticks: 1, snapshot: this.mutableAccess }));
    this.tickCallbacks.forEach(callback => callback(this.currentTick));
  }

  /** The centre hexes, where a site's plants and seed start. */
  private centre(): WorldChunk[] {
    return centreChunks((x, y) => this.chunkAt(x, y), this.config.worldWidth, this.config.worldHeight, this.centerSeedAreaRadius);
  }

  private seedCenterArea(speciesId: string, opts: SeedOptions): void {
    this.projectionEdited = true;
    seedArea(this.centre(), speciesId, opts, domain => this.rngManager.getRNG(domain));
  }

  /**
   * Execute player intervention
   * Now validates cost/cooldown via InterventionManager if available
   */
  executeIntervention(intervention: PlayerIntervention): boolean {
    if (!this.chunks.has(intervention.chunkId)) return false;
    if (this.interventionManager) {
      const validation = this.interventionManager.validateIntervention(intervention.type, this.currentTick);
      if (!validation.valid) return false;
    }
    if (intervention.type === 'plant' && !SpeciesRegistry.getInstance().getSpecies(intervention.data?.speciesId)) return false;
    try {
      this.syncRuntime();
      this.applyRuntimeResponse(this.runtime.request({ op: 'command', command: intervention }));
      this.activeChunks.add(intervention.chunkId);
      return true;
    } catch (error) {
      console.warn('Intervention rejected:', error);
      return false;
    }
  }

  /** Seeds in the player's pouch per species. Only commands and syncs change it, and both return a snapshot. */
  getInventory(): Readonly<Record<string, number>> {
    return this.runtimeSnapshot?.inventory ?? {};
  }

  /** Seeds in the pouch per species and the site each was set on ("" for packet seed). */
  getPouch(): Readonly<Record<string, Record<string, number>>> {
    return this.runtimeSnapshot?.pouch ?? {};
  }

  /** The whole pouch, seed by seed with its genetics, for carrying to another site. */
  exportPouch(): unknown[] {
    return (this.runtime.request({ op: 'export' }).state as { inventory?: unknown[] }).inventory ?? [];
  }

  /** Replace the pouch with seeds carried from another site. */
  importPouch(seeds: unknown[]): void {
    this.syncRuntime(true);
    this.runtime.request({ op: 'sync', inventory: seeds });
    this.applyRuntimeResponse(this.runtime.request({ op: 'snapshot' }));
  }

  /** Plants the player follows, by instance id, as of the latest tick. */
  getTags(): Readonly<Record<string, Tag>> {
    this.refreshProjection();
    return this.runtimeSnapshot?.tags ?? {};
  }

  /** The player's crosses, for the notebook. */
  getCrosses(): readonly Cross[] {
    this.refreshProjection();
    return this.runtimeSnapshot?.crosses ?? [];
  }

  /** Each species' trait spread when first recorded here. */
  getBaselines(): Readonly<Record<string, Baseline>> {
    this.refreshProjection();
    return this.runtimeSnapshot?.baselines ?? {};
  }

  /** Fresh seeds for the pouch: a starter packet or a reward. */
  addSeeds(counts: Record<string, number>): void {
    this.syncRuntime();
    this.runtime.request({ op: 'sync', addSeeds: counts });
    this.applyRuntimeResponse(this.runtime.request({ op: 'snapshot' }));
  }

  /** Into the pouch from the soil's seed bank: seed set on this site, of its commonest kinds. */
  saveSeed(kinds: number, perKind: number): void {
    this.syncRuntime();
    this.runtime.request({ op: 'sync', saveSeed: { kinds, perKind } });
    this.applyRuntimeResponse(this.runtime.request({ op: 'snapshot' }));
  }

  /** Get chunk by coordinates */
  getChunk(x: number, y: number): WorldChunk | null {
    this.grantMutableAccess();
    return this.chunkAt(x, y);
  }

  /** Read-only chunk as of the latest tick. Unlike getChunk, it never makes ticks slower. */
  readChunk(x: number, y: number): Readonly<WorldChunk> | null {
    return this.chunkAt(x, y);
  }

  /** Read-only chunks as of the latest tick. Unlike getAllChunks, it never makes ticks slower. */
  readChunks(): ReadonlyMap<string, Readonly<WorldChunk>> {
    return this.chunks;
  }

  /** Read-only chunks with every plant in full (place, pollen, genetics), for panels that show individuals. */
  readChunksDetailed(): ReadonlyMap<string, Readonly<WorldChunk>> {
    this.refreshProjection(true);
    return this.projection;
  }

  /** The world in figures: species, vitality and pollution across the hexes, and the time of year. */
  getStatistics() {
    return summarize(this.chunks, {
      tick: this.currentTick,
      activeChunks: this.activeChunks.size,
      simDays: this.simTimeDays,
      timePerTickMinutes: this.timePerTickMinutes,
      config: this.config,
    });
  }

  applyScenarioConditions(conditions: ScenarioConditions): void {
    this.projectionEdited = true;
    applyGround(this.chunks, conditions);
    conditions.establishedSpecies?.forEach(speciesId => establishPlants(this.centre(), speciesId, 2, domain => this.rngManager.getRNG(domain)));
    // Seed of the site's starting plants in the centre.
    conditions.initialSpecies?.forEach(speciesId => {
      this.seedCenterArea(speciesId, { clearExistingSpeciesSeeds: false, maturityTicks: 1, viability: 0.9, seedsPerChunk: 2 });
    });
  }

  getCurrentTick(): number {
    return this.currentTick;
  }

  /** Export simulation state */
  exportState(): any {
    this.syncRuntime();
    // Export a detached JSON-safe value.
    return JSON.parse(encodeSimulationState({
      schemaVersion: 2,
      backend: 'rust-ecs',
      config: this.config,
      currentTick: this.currentTick,
      simTimeDays: this.simTimeDays,
      timePerTickMinutes: this.timePerTickMinutes,
      chunks: Array.from(this.chunks.entries()).map(([id, chunk]) => [id, chunk.exportState()]),
      activeChunks: Array.from(this.activeChunks).sort(),
      rngState: this.rngManager.exportState(),
      eventJournal: this.eventJournal.exportToJSON(),
      interventionState: this.interventionManager?.exportState(),
      rustState: this.runtime.request({ op: 'export' }).state
    }));
  }

  /** Import simulation state */
  importState(serialized: any): void {
    const { runtime, response, config, minutes, rng, manager, activeChunks, eventJournal, interventionState } = readSave(serialized);
    this.runtime = runtime;
    this.config = config;
    this.timePerTickMinutes = minutes;
    this.yearLengthDays = config.seasonLengthTicks * 4;
    this.rngManager = rng;
    this.activeChunks = activeChunks;
    this.applyRuntimeResponse(response);
    this.eventJournal.clear();
    if (eventJournal) this.eventJournal.importFromJSON(eventJournal);
    this.eventJournal.setCurrentTick(this.currentTick);
    if (interventionState) {
      this.interventionManager ??= new InterventionManager();
      this.interventionManager.importState(manager.exportState());
    }
  }

  // Public accessors for integration
  onTick(callback: (tick: number) => void): void {
    this.tickCallbacks.push(callback)
  }

  getConfig(): SimulationConfig {
    return this.config;
  }

  getAllChunks(): Map<string, WorldChunk> {
    this.grantMutableAccess();
    return this.chunks;
  }

  getActiveChunkIds(): Set<string> {
    return this.activeChunks;
  }

  // Activate all chunks in the world (used by EcoSim view)
  activateAllChunks(): void {
    this.activeChunks.clear()
    this.chunks.forEach((_chunk, id) => this.activeChunks.add(id))
  }

  // Emit a simulation event (exposed for systems/UI)
  emitEvent(type: EventType, data: any, chunkId?: string, playerId?: string): void {
    this.eventJournal.recordEvent(type, data, chunkId, playerId)
  }

  private initializeRuntime(): void {
    this.projectionEdited = false; // init sends the whole projection
    this.applyRuntimeResponse(this.runtime.request({
      op: 'init',
      config: this.config,
      chunks: Array.from(this.chunks.values(), chunk => chunk.exportState()),
      speciesDefinitions: SpeciesRegistry.getInstance().getAllSpecies(), faunaDefinitions: FAUNA, fungusDefinitions: FUNGI
    }));
  }

  private syncRuntime(includeDefinitions = false): void {
    const signature = this.mutableAccess ? this.signature() : '';
    const edited = this.projectionEdited || signature !== this.projectionSignature;
    if (!includeDefinitions && !edited && this.runtimeMinutes === this.timePerTickMinutes) return;
    this.runtime.request({
      op: 'sync',
      config: { ...this.config, timePerTickMinutes: this.timePerTickMinutes },
      // Only an edited projection is sent: an unedited one may be stale and would roll Rust back.
      ...(edited ? { chunks: Array.from(this.chunks.values(), chunk => chunk.exportState()) } : {}),
      ...(includeDefinitions ? { speciesDefinitions: SpeciesRegistry.getInstance().getAllSpecies(), faunaDefinitions: FAUNA, fungusDefinitions: FUNGI } : {})
    });
    this.projectionSignature = signature;
    this.projectionEdited = false;
    this.runtimeMinutes = this.timePerTickMinutes;
  }

  private applyRuntimeResponse(response: RuntimeResponse): void {
    if (response.snapshot) {
      const snapshot = response.snapshot;
      this.projectionDetailed = true;
      this.runtimeSnapshot = snapshot;
      snapshot.hybrids?.forEach(hybrid => SpeciesRegistry.getInstance().addHybrid(hybrid));
      this.currentTick = snapshot.tick;
      this.simTimeDays = snapshot.simTimeDays;
      this.projectionStale = false;
      const seen = new Set<string>();
      for (const state of snapshot.chunks) {
        seen.add(state.id);
        let chunk = this.projection.get(state.id);
        if (!chunk) {
          chunk = new WorldChunk(state.x, state.y, state.rngSeed ?? 0);
          this.projection.set(state.id, chunk);
        }
        chunk.importState({ species: [], ritualResidues: [], seedBank: [], ...state });
        for (const key of ['canopyState', 'hydrologyState', 'pollinatorFlow', 'pollinatorDensity', 'birds', 'birdsTotal', 'birdsActivity', 'fauna', 'canopyLayers', 'groundLight']) {
          if (key in state) (chunk as any)[key] = state[key];
        }
        (chunk as any).simTimeDays = snapshot.simTimeDays;
        (chunk as any).__getChunk = (x: number, y: number) => this.chunkAt(x, y);
        (chunk as any).__emitEvent = (type: EventType, data: unknown) => this.emitEvent(type, data, chunk!.id);
      }
      for (const id of this.projection.keys()) if (!seen.has(id)) this.projection.delete(id);
      this.projectionSignature = this.mutableAccess ? this.signature() : '';
      this.runtimeMinutes = this.timePerTickMinutes;
    } else if (response.tick !== undefined) {
      this.currentTick = response.tick;
      this.simTimeDays = response.simTimeDays ?? this.simTimeDays;
      this.projectionStale = true;
    }
    this.eventJournal.setCurrentTick(this.currentTick);
    for (const event of response.events ?? []) {
      const action = event.data as Partial<PlayerIntervention> | undefined;
      const type = event.type === 'player_intervention' && action?.type ? `player_${action.type}` : event.type;
      this.eventJournal.recordEvent(type as EventType, event.data, event.chunkId, action?.playerId);
    }
  }

  getEventJournal(): EventJournal { return this.eventJournal; }

  getActiveWeatherEvents(): any[] {
    this.refreshProjection();
    return this.runtimeSnapshot?.weatherEvents ?? [];
  }

  /** Reproducibility fingerprint excludes UI pacing and diagnostic timing. */
  getDeterministicStateHash(): string {
    this.syncRuntime();
    const text = encodeSimulationState({
      rustState: this.runtime.request({ op: 'export' }).state,
      rngState: this.rngManager.exportState(),
    });
    let hash = 2166136261;
    for (let index = 0; index < text.length; index++) hash = Math.imul(hash ^ text.charCodeAt(index), 16777619);
    return (hash >>> 0).toString(16).padStart(8, '0');
  }

  tick(): void { this.update(); }

  advance(ticks: number): void {
    if (!Number.isSafeInteger(ticks) || ticks < 0) throw new Error('Tick count must be a non-negative integer');
    for (let index = 0; index < ticks; index++) this.update();
  }

  activateChunk(id: string): void { if (this.chunks.has(id)) this.activeChunks.add(id); }

}
