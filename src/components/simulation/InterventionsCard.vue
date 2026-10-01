<template>
  <section class="intervention-panel nv-panel p-3">
    <h3 class="nv-subheading">Interventions</h3>
    <div class="mt-1 grid grid-cols-3 gap-1">
      <button
        v-for="action in ACTIONS"
        :key="action.id"
        type="button"
        class="nv-btn flex flex-col items-center gap-0.5 px-0.5 py-1.5"
        :title="action.hint"
        :data-intervention="action.id"
        :aria-pressed="armed === action.id"
        @click="$emit('toggle', action.id)"
      >
        <img :src="nv(action.icon)" alt="" class="h-6 w-6 object-contain" />
        <span>{{ action.label }}</span>
      </button>
    </div>
    <template v-if="pouch.length">
      <label class="nv-small nv-muted mt-1.5 block" for="nv-plant-species">Seeds in your pouch</label>
      <select id="nv-plant-species" v-model="choice" class="nv-btn mt-0.5 w-full">
        <option v-for="seed in pouch" :key="seed.key" :value="seed.key">{{ seed.label }}</option>
      </select>
    </template>
    <p v-else class="nv-small nv-muted mt-1.5">No seeds yet. Collect them from ripe plants.</p>
    <p v-if="armed" class="nv-small mt-1 text-center font-bold">Click a hex to {{ armed === 'plant' ? 'see how it would fare' : 'apply' }}</p>
  </section>
</template>

<script setup lang="ts">
import { nv } from './nouveauAssets'
import type { PouchOption } from '@/game/seeds'

/** The tools for a hex (plant, restore water, clean) and the seed in the pouch to plant. */
defineProps<{ armed: string | null; pouch: PouchOption[] }>()
defineEmits<{ toggle: [id: 'plant' | 'irrigate' | 'cleanse'] }>()
const choice = defineModel<string | undefined>('choice')

const ACTIONS = [
  { id: 'plant', label: 'Plant', icon: 'icon-plants', hint: 'Plant the selected species in a hex' },
  { id: 'irrigate', label: 'Restore', icon: 'icon-restore', hint: 'Restore water to a hex' },
  { id: 'cleanse', label: 'Clean', icon: 'icon-clean', hint: 'Cleanse pollution from a hex' },
] as const
</script>
