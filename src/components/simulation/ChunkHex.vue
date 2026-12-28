<template>
  <button
    type="button"
    role="gridcell"
    class="hex-cell overflow-hidden bg-slate-900/40 transition-transform duration-200 ease-out hover:-translate-y-1 hover:shadow-[0_12px_18px_rgba(6,148,162,0.25)] focus-visible:outline-none"
    :class="isSelected ? 'ring-2 ring-sky-400/70 ring-offset-[3px] ring-offset-slate-900' : 'ring-0 ring-offset-0'"
    :style="hexBackground"
    :title="tooltip"
    @mouseenter="emit('hover', { x: chunk.x, y: chunk.y })"
    @mouseleave="emit('unhover')"
    @click="emit('select', { x: chunk.x, y: chunk.y })"
  >
    <div class="hex-overlay absolute inset-0 pointer-events-none transition-colors duration-200" :style="{ backgroundColor: overlayColor }"></div>
    <!-- Selection rim, shown only by tessellated maps (see ChunkGrid .hex-map) -->
    <svg v-if="isSelected" class="hex-outline pointer-events-none absolute inset-0 h-full w-full" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      <polygon points="50,0 100,25 100,75 50,100 0,75 0,25" fill="rgba(244,215,122,0.06)" stroke="#f4d77a" stroke-width="6" vector-effect="non-scaling-stroke" />
    </svg>
    <!-- Neighbours of the selected hex: where water runs, insects fly and seed falls -->
    <svg v-if="isNeighbour && !isSelected" class="hex-outline pointer-events-none absolute inset-0 h-full w-full" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      <polygon points="50,0 100,25 100,75 50,100 0,75 0,25" fill="none" stroke="rgba(244,215,122,0.45)" stroke-width="2" stroke-dasharray="4 4" vector-effect="non-scaling-stroke" />
    </svg>
    <!-- Standing water catches the light -->
    <div v-if="((chunk as any).biomeState?.standingWater ?? 0) > 0.05" class="hex-shimmer pointer-events-none absolute inset-0" aria-hidden="true"></div>
    <!-- Trouble, and what the player made or found here -->
    <span v-if="marks.length" class="hex-marks pointer-events-none" :aria-label="marks.map(m => m.label).join(', ')">
      <span v-for="mark in marks" :key="mark.icon" class="hex-mark" :class="`hex-mark--${mark.icon}`" :title="mark.label"><LineIcon :name="mark.icon" /></span>
    </span>
    <!-- Animals present, drawn by tessellated maps (see ChunkGrid .hex-map) -->
    <span v-for="sprite in sprites" :key="sprite.key" class="hex-sprite pointer-events-none" :class="`hex-sprite--${sprite.group}`" :style="sprite.style" aria-hidden="true">
      <img :src="sprite.icon" alt="" />
    </span>

    <!-- Contemplative View Hover Tooltip -->
    <div
      v-if="contemplative && isHovered"
      class="contemplative-tooltip"
    >
      <div class="tooltip-header">
        <span class="tooltip-coords">({{ chunk.x }}, {{ chunk.y }})</span>
        <span class="tooltip-biome">{{ biomeTypeName }}</span>
      </div>
      <div class="tooltip-stats">
        <div class="tooltip-stat">
          <span class="stat-icon">💚</span>
          <span class="stat-label">Vitality</span>
          <span class="stat-value">{{ formatPercent((chunk.biomeState?.vitality || 0)) }}</span>
        </div>
        <div class="tooltip-stat">
          <span class="stat-icon">💧</span>
          <span class="stat-label">Moisture</span>
          <span class="stat-value">{{ formatPercent((chunk.biomeState?.moisture || 0)) }}</span>
        </div>
        <div v-if="speciesSummary" class="tooltip-species">
          <span class="stat-icon">🌱</span>
          <span>{{ speciesSummary }}</span>
        </div>
        <div v-if="pollinatorInfo" class="tooltip-stat">
          <span class="stat-icon">🐝</span>
          <span>{{ pollinatorInfo }}</span>
        </div>
      </div>
    </div>
  </button>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { SpeciesRegistry } from '@/simulation/SpeciesRegistry';
import type { VizMode } from './types';
import type { ChunkGridEntry } from './chunkGridLayout';
import { getHexOverlayColor } from '@/composables/useSeasonalAtmosphere';
import { HABITAT_LOOK, SPRITE_ICON } from './habitatLook';
import { hash, plantedTile } from './plantedTile';
import LineIcon from './LineIcon.vue';
import type { LineIconName } from './lineIcons';
import type { HexMarks } from '@/game/mapMarks';
import { describeHex } from '@/game/hexDescription';

// Animals drawn per hex: a few sprites hint at abundance without cluttering the map.
const MAX_SPRITES = 6;

const props = defineProps<{
  chunk: ChunkGridEntry;
  vizMode: VizMode;
  isSelected: boolean;
  isHovered: boolean;
  /** Touches the selected hex. */
  isNeighbour?: boolean;
  /** Tagged plants and waiting crosses here. */
  playerMarks?: HexMarks;
  contemplative?: boolean;
  seasonName?: string;
}>();

const emit = defineEmits<{
  (e: 'select', payload: { x: number; y: number }): void;
  (e: 'hover', payload: { x: number; y: number }): void;
  (e: 'unhover'): void;
}>();

const description = computed(() => describeHex(props.chunk as any));

const tooltip = computed(() => {
  // Animals are left to the hex card, which names only those the player has met.
  const { title, state } = description.value;
  const story = state.startsWith(title) ? state : `${title}. ${state}`;
  return props.playerMarks?.trouble ? `${story} ${props.playerMarks.trouble}` : story;
});

// Markers for trouble, what the player made (samples, tags, crosses) and found (fungi, dead wood), in that order.
const marks = computed(() => {
  const chunk = props.chunk as any;
  const list: Array<{ icon: LineIconName; label: string }> = [];
  if (props.playerMarks?.trouble) list.push({ icon: 'trouble', label: props.playerMarks.trouble });
  if (chunk.sample) list.push({ icon: 'sample', label: 'Sampled' });
  if (props.playerMarks?.tagged) list.push({ icon: 'tag', label: `${props.playerMarks.tagged} tagged` });
  if (props.playerMarks?.crossing) list.push({ icon: 'cross', label: 'A cross waits for its seedlings' });
  if (props.playerMarks?.strandline) list.push({ icon: 'seeds', label: `${props.playerMarks.strandline} seeds on the strandline` });
  if (chunk.fruiting?.length) list.push({ icon: 'fungi', label: 'Fungi fruiting' });
  if (chunk.beaver === 'lodge' || chunk.beaver === 'dam') list.push({ icon: 'deadwood', label: chunk.beaver === 'lodge' ? 'Beaver lodge and dam' : 'An abandoned beaver dam' });
  else if ((chunk.biomeState?.deadwood ?? 0) > 0.1) list.push({ icon: 'deadwood', label: 'Dead wood' });
  return list;
});
const look = computed(() => HABITAT_LOOK[description.value.habitat]);

const sprites = computed(() =>
  description.value.animals
    .filter(animal => SPRITE_ICON[animal.group])
    .flatMap(animal => Array.from({ length: Math.min(3, Math.ceil(animal.count / 3)) }, (_, i) => {
      const h = hash(`${props.chunk.x},${props.chunk.y}:${animal.id}:${i}`);
      return {
        key: `${animal.id}-${i}`,
        round: i,
        group: animal.group,
        icon: SPRITE_ICON[animal.group],
        style: { left: `${18 + (h % 60)}%`, top: `${22 + ((h >>> 8) % 52)}%`, animationDelay: `${-((h >>> 16) % 3000) / 1000}s` },
      };
    }))
    // Every animal here is drawn once before any is drawn twice, so a pair of birds is not crowded out by bees.
    .sort((a, b) => a.round - b.round)
    .slice(0, MAX_SPRITES)
);

const hexBackground = computed(() => ({
  backgroundImage: `url("${plantedTile(props.chunk.id, description.value)}")`,
  backgroundSize: 'cover',
  backgroundRepeat: 'no-repeat',
  backgroundPosition: 'center',
}));

const overlayColor = computed(() => {
  if (props.contemplative) {
    // Use naturalistic colors in contemplative mode
    return getHexOverlayColor(look.value.biome, props.seasonName || 'spring', props.chunk.biomeState?.vitality || 0.5);
  }
  return overlayFill(props.chunk, props.vizMode);
});

const speciesSummary = computed(() => speciesText(props.chunk));

const biomeTypeName = computed(() => description.value.title);

const pollinatorInfo = computed(() => {
  const density = (props.chunk as any).pollinatorDensity ?? 0;
  if (density < 0.2) return null;
  return `Pollinators: ${Math.round(density * 100)}%`;
});


function overlayFill(chunk: ChunkGridEntry, vizMode: VizMode): string {
  const bs = chunk.biomeState ?? {};
  switch (vizMode) {
    case 'vitality':
      return `rgba(34,197,94,${0.18 + (bs.vitality ?? 0) * 0.35})`;
    case 'moisture':
      return `rgba(56,189,248,${0.18 + (bs.moisture ?? 0) * 0.35})`;
    case 'pollution':
      return `rgba(248,113,113,${0.18 + (bs.pollution ?? 0) * 0.35})`;
    case 'diversity':
      return `rgba(192,132,252,${0.18 + (bs.diversity ?? 0) * 0.35})`;
    case 'temperature': {
      const t = Math.max(0, Math.min(1, (((chunk as any).climateState?.temperature ?? 14) as number) / 30));
      return `rgba(251,146,60,${0.18 + t * 0.35})`;
    }
    case 'species': {
      const n = Math.max(0, Math.min(1, countSpecies(chunk) / 12));
      return `rgba(45,212,191,${0.18 + n * 0.35})`;
    }
    case 'succession':
      return `rgba(251,191,36,${0.18 + (bs.succession ?? 0) * 0.35})`;
    case 'pollinators':
      return `rgba(244,114,182,${0.18 + (((chunk as any).pollinatorDensity ?? 0) as number) * 0.35})`;
    case 'rgb':
    default:
      return 'rgba(15,23,42,0.25)';
  }
}

function formatPercent(value: number | undefined): string {
  if (!Number.isFinite(value)) return '—';
  return `${Math.round(Math.max(0, Math.min(100, (value as number) * 100)))}%`;
}

function countSpecies(chunk: ChunkGridEntry): number {
  const raw = (chunk as any).species;
  if (raw instanceof Map) return raw.size;
  if (Array.isArray(raw)) return raw.length;
  if (raw && typeof raw.size === 'number') return raw.size;
  return 0;
}

function speciesText(chunk: ChunkGridEntry): string {
  try {
    const registry = SpeciesRegistry.getInstance();
    const species = chunk.species;
    const values = species instanceof Map ? Array.from(species.values()) : Array.isArray(species) ? species : [];
    if (!values.length) return '';
    const counts = new Map<string, number>();
    values.forEach((entry: any) => counts.set(entry.speciesId, (counts.get(entry.speciesId) || 0) + 1));
    return Array.from(counts.entries())
      .sort((left, right) => right[1] - left[1])
      .map(([id, count]) => `${abbrev(registry.getSpecies(id)?.name || id)}×${count}`)
      .join(' / ');
  } catch {
    return '';
  }
}

function abbrev(name: string): string {
  if (!name) return '';
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  const clean = name.replace(/[^a-zA-Z]/g, '');
  return clean.slice(0, 3).toUpperCase();
}

</script>

<style>
@layer components {
  .hex-cell {
    width: var(--hex-width);
    height: var(--hex-height);
    will-change: transform;
    border-radius: 16%;
    position: relative;
    transition: transform 300ms ease, box-shadow 300ms ease;
  }

  .hex-outline,
  .hex-sprite {
    display: none;
  }

  .hex-overlay {
    transition: background-color 600ms ease;
  }

  /* Contemplative Tooltip */
  .contemplative-tooltip {
    position: absolute;
    bottom: 110%;
    left: 50%;
    transform: translateX(-50%);
    min-width: 180px;
    padding: 0.75rem;
    background: rgba(62, 48, 38, 0.95);
    backdrop-filter: blur(8px);
    border: 1px solid rgba(139, 92, 66, 0.5);
    border-radius: 0.75rem;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
    pointer-events: none;
    z-index: 1000;
    animation: tooltip-fade-in 250ms ease-out;
  }

  @keyframes tooltip-fade-in {
    from {
      opacity: 0;
      transform: translateX(-50%) translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateX(-50%) translateY(0);
    }
  }

  .tooltip-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.5rem;
    padding-bottom: 0.5rem;
    border-bottom: 1px solid rgba(139, 92, 66, 0.3);
  }

  .tooltip-coords {
    font-size: 0.7rem;
    color: rgb(180, 160, 140);
    font-family: 'SF Mono', monospace;
  }

  .tooltip-biome {
    font-size: 0.75rem;
    font-weight: 600;
    color: rgb(210, 184, 156);
  }

  .tooltip-stats {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }

  .tooltip-stat {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.7rem;
    color: rgb(200, 180, 160);
  }

  .stat-icon {
    font-size: 0.9rem;
  }

  .stat-label {
    flex: 1;
    color: rgb(180, 160, 140);
  }

  .stat-value {
    font-weight: 600;
    color: rgb(210, 184, 156);
    font-family: 'SF Mono', monospace;
  }

  .tooltip-species {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.7rem;
    color: rgb(180, 220, 150);
    margin-top: 0.25rem;
    padding-top: 0.375rem;
    border-top: 1px solid rgba(139, 92, 66, 0.2);
  }
}
</style>
