<template>
  <section class="nv-panel flex-1 p-3">
    <div class="flex items-center justify-between">
      <h2 class="nv-heading">Restoration site</h2>
      <button type="button" class="nv-link" @click="$emit('sites')">Sites</button>
    </div>
    <div class="mt-1.5 flex gap-2.5">
      <img :src="scene" alt="" class="h-16 w-16 flex-shrink-0 rounded border border-[#8a6d1f] object-cover" />
      <div class="min-w-0">
        <p class="font-bold leading-tight">{{ name }}</p>
        <p class="nv-small nv-muted">{{ blurb }}</p>
      </div>
    </div>
    <ol class="mt-2 grid gap-0.5" aria-label="Restoration stages">
      <li v-for="(step, index) in STAGES.slice(1)" :key="step.title" class="nv-row text-[0.8rem]">
        <span class="flex min-w-0 items-center gap-1.5">
          <span class="nv-check" :aria-checked="stage > index" role="checkbox" aria-readonly="true"></span>
          <span :class="stage === index ? 'font-bold' : ''">{{ step.title }}</span>
        </span>
      </li>
    </ol>
    <p v-if="next" class="nv-small mt-1">Next: {{ next }}</p>
    <p v-else class="nv-small mt-1 font-bold">Restored.</p>
    <ul v-if="lacks.length" class="nv-small mt-1.5 grid gap-0.5" aria-label="What the land lacks">
      <li v-for="lack in lacks" :key="lack" class="nv-muted">{{ lack }}</li>
    </ul>
  </section>
</template>

<script setup lang="ts">
import { STAGES } from '@/game/sites'

/** The site, the stages of its restoration so far, and what the next one asks. */
defineProps<{ name: string; blurb: string; scene: string; stage: number; next: string | null; lacks: string[] }>()
defineEmits<{ sites: [] }>()
</script>
