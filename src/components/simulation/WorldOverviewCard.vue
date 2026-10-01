<template>
  <section class="nv-ornate">
    <h2 class="nv-heading">World Overview</h2>
    <div class="nv-nums mt-1.5 grid gap-1 text-sm">
      <div v-for="row in rows" :key="row.label" class="nv-row">
        <span class="flex items-center gap-2"><img :src="nv(row.icon)" alt="" class="h-5 w-5 object-contain" />{{ row.label }}</span>
        <span class="flex items-center gap-2">
          <Sparkline :values="trend.map(point => point[row.label] ?? 0)" :label="`${row.label} over the last ${trend.length} weeks`" />
          <span v-if="row.bar !== undefined" class="nv-bar inline-block w-20" :class="row.barClass"><span :style="{ width: `${Math.round(row.bar * 100)}%` }"></span></span>
          <strong v-if="row.bar === undefined" class="min-w-[2.25rem] text-right text-base font-normal">{{ row.value }}</strong>
        </span>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Sparkline from './Sparkline.vue'
import { nv } from './nouveauAssets'
import { speciesInfo } from '@/game/speciesInfo'

/** The world's health and life at a glance, each with its trend over the last weeks (a point a week). */
const props = defineProps<{ chunks: any[]; vitality: number; pollution: number; day: number }>()

interface Row { label: string; icon: string; value: string | number; bar?: number; barClass?: string }
const TREND_WEEKS = 24

const fmt01 = (value: number) => (Number.isFinite(value) ? value.toFixed(2) : '—')
const cleanliness = computed(() => Math.max(0, Math.min(1, 1 - (props.pollution || 0))))

// What lives on the map now: kinds of plants and animals, and how many plants.
const life = computed(() => {
  const plants = new Set<string>(), birds = new Set<string>(), pollinators = new Set<string>()
  let plantCount = 0
  for (const chunk of props.chunks) {
    chunk.species?.forEach((plant: { speciesId: string }) => { plants.add(plant.speciesId); plantCount += 1 })
    for (const [id, count] of Object.entries((chunk.fauna ?? {}) as Record<string, number>)) {
      if (count >= 1) (speciesInfo(id).kind === 'bird' ? birds : pollinators).add(id)
    }
  }
  return { plantKinds: plants.size, plantCount, birdKinds: birds.size, pollinatorKinds: pollinators.size }
})

const rows = computed<Row[]>(() => [
  { label: 'Vitality', icon: 'icon-vitality', value: fmt01(props.vitality), bar: props.vitality, barClass: 'nv-bar-leaf' },
  { label: 'Cleanliness', icon: 'icon-moisture', value: fmt01(cleanliness.value), bar: cleanliness.value, barClass: 'nv-bar-water' },
  { label: 'Plant species', icon: 'icon-species', value: life.value.plantKinds },
  { label: 'Plants', icon: 'icon-plants', value: life.value.plantCount },
  { label: 'Bird species', icon: 'icon-birds', value: life.value.birdKinds },
  { label: 'Pollinator species', icon: 'icon-pollinators', value: life.value.pollinatorKinds },
])

const trend = ref<Array<Record<string, number>>>([])
// A point each time a week passes.
watch(() => props.day, (day, before) => {
  if (Math.floor(day / 7) <= Math.floor(before / 7)) return
  const point = Object.fromEntries(rows.value.map(row => [row.label, row.bar ?? Number(row.value)]))
  trend.value = [...trend.value, point].slice(-TREND_WEEKS)
})
</script>
