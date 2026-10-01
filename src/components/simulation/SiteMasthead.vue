<template>
  <header class="nv-masthead flex flex-shrink-0 flex-wrap items-center gap-x-5 gap-y-2 px-3 py-1.5 sm:flex-nowrap sm:px-5">
    <h1 class="nv-wordmark text-3xl sm:text-[2.6rem]">EcoSim</h1>
    <div class="leading-tight">
      <p class="nv-display text-2xl text-[#f6eeda] sm:text-[1.7rem]">{{ seasonLabel }}</p>
      <p class="nv-nums whitespace-nowrap text-base text-[#e8d5a3]/85">Year {{ year }} · Day {{ day }}</p>
    </div>
    <div class="relative order-last mx-auto sm:order-none" role="img" :aria-label="`Season: ${seasonLabel}`">
      <img :src="nv('seasons')" alt="" class="h-12 w-auto sm:h-16" />
      <span class="nv-season-mark" :style="{ left: `${4.6 + seasonIndex * 22.8}%` }" aria-hidden="true"></span>
    </div>
    <!-- On a phone the dock carries the Codex and Sites -->
    <div class="ml-auto hidden items-center gap-1.5 sm:flex">
      <button type="button" class="research-panel nv-img-btn" title="Codex" aria-label="Open the Codex" @click="$emit('codex')"><img :src="nv('btn-journal')" alt="" /></button>
      <button type="button" class="nv-img-btn" title="Contemplative view" aria-label="Switch to contemplative view" @click="$emit('calm')"><img :src="nv('btn-settings')" alt="" /></button>
      <button type="button" class="nv-img-btn" title="Restoration sites" aria-label="Restoration sites" @click="$emit('sites')"><img :src="nv('btn-map')" alt="" /></button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { nv } from './nouveauAssets'

/** The name, the date and the season wheel, with the Codex, calm view and sites at hand. */
defineProps<{ seasonLabel: string; seasonIndex: number; year: number; day: number }>()
defineEmits<{ codex: []; calm: []; sites: [] }>()
</script>
