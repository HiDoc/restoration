/**
 * @vitest-environment jsdom
 */
import { describe, expect, it, vi } from 'vitest';
import { createApp, nextTick } from 'vue';
import ChunkHex from '@/components/simulation/ChunkHex.vue';
import type { ChunkGridEntry } from '@/components/simulation/chunkGridLayout';
import type { HexMarks } from '@/game/mapMarks';
import type { VizMode } from '@/components/simulation/types';

type RenderOptions = Partial<{
  chunk: ChunkGridEntry;
  vizMode: VizMode;
  isSelected: boolean;
  isHovered: boolean;
  playerMarks: HexMarks;
}>;

describe('ChunkHex', () => {
  const baseChunk: ChunkGridEntry = {
    id: '0-0',
    x: 0,
    y: 0,
    biomeState: {
      vitality: 0.5,
      moisture: 0.4,
      pollution: 0.2,
      canopy: 0.3,
      succession: 0.1,
      diversity: 0.25,
    },
    pollinatorDensity: 0.6,
  };

  const renderHex = (overrides: RenderOptions = {}) => {
    const chunk = { ...baseChunk, ...overrides.chunk } as ChunkGridEntry;
    const container = document.createElement('div');
    document.body.appendChild(container);

    const events = {
      hover: vi.fn(),
      unhover: vi.fn(),
      select: vi.fn(),
    };

    const app = createApp(ChunkHex, {
      chunk,
      vizMode: overrides.vizMode ?? 'vitality',
      isSelected: overrides.isSelected ?? false,
      isHovered: overrides.isHovered ?? false,
      playerMarks: overrides.playerMarks,
      onHover: events.hover,
      onUnhover: events.unhover,
      onSelect: events.select,
    });

    app.mount(container);

    const cell = container.querySelector('[role="gridcell"]') as HTMLElement | null;
    if (!cell) throw new Error('Failed to render ChunkHex gridcell');

    return {
      container,
      cell,
      chunk,
      events,
      unmount: () => {
        app.unmount();
        if (container.parentNode) container.parentNode.removeChild(container);
      },
    };
  };

  it('emits hover, unhover, and select events with coordinates', async () => {
    const { cell, events, unmount } = renderHex();

    cell.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
    await nextTick();
    cell.dispatchEvent(new MouseEvent('mouseleave', { bubbles: true }));
    await nextTick();
    cell.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await nextTick();

    expect(events.hover).toHaveBeenCalledWith({ x: 0, y: 0 });
    expect(events.unhover).toHaveBeenCalledTimes(1);
    expect(events.select).toHaveBeenCalledWith({ x: 0, y: 0 });

    unmount();
  });

  it('says in words what the hex is, and marks the trouble there', async () => {
    const bluebells = [{ speciesId: 'wild_bluebell', phenologyStage: 'flowering' }];
    // The bee is left unnamed: the player may not have met it yet.
    const { container, cell, unmount } = renderHex({ chunk: { ...baseChunk, species: bluebells, fauna: { buff_tailed_bumblebee: 3 } } as ChunkGridEntry, playerMarks: { tagged: 0, crossing: false, trouble: 'Scrub is shading 1 hex.' } });
    await nextTick();

    expect(cell.title).toBe('Bluebell meadow. Bluebell in flower. Scrub is shading 1 hex.');
    expect(container.querySelector('.hex-mark--trouble')?.getAttribute('title')).toBe('Scrub is shading 1 hex.');
    unmount();

    const calm = renderHex();
    expect(calm.cell.title).toBe('Bare ground, waiting for seed.');
    expect(calm.container.querySelector('.hex-mark')).toBeNull();
    calm.unmount();
  });

  it('draws every animal once before drawing any twice', async () => {
    const { container, unmount } = renderHex({ chunk: { ...baseChunk, fauna: { peacock: 9, tawny_mining_bee: 9, skylark: 1 } } as ChunkGridEntry });
    await nextTick();

    const groups = [...container.querySelectorAll('.hex-sprite')].map(el => el.className.match(/hex-sprite--(\w+)/)?.[1]);
    expect(groups).toHaveLength(6);
    expect(groups).toContain('bird');

    unmount();
  });
});
