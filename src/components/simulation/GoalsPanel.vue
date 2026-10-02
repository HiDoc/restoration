<template>
  <section class="nv-ornate" aria-label="Goals">
    <div class="flex items-baseline justify-between gap-2">
      <h2 class="nv-heading text-lg">Goals</h2>
      <span class="nv-small nv-muted nv-nums">{{ doneCount }} done</span>
    </div>
    <p v-if="!current" class="nv-small mt-1">Every goal is done. The site is yours to tend.</p>
    <ol v-else class="mt-1.5 grid gap-1">
      <li class="nv-step" aria-current="step">
        <span class="nv-step-num">1</span>
        <div>
          <p class="text-[0.95rem] font-bold leading-tight">{{ current.title }}</p>
          <p class="nv-small nv-muted">{{ current.description }}</p>
          <p v-if="current.targetValue > 1" class="nv-small nv-nums">{{ Math.min(Math.round(value), current.targetValue) }} / {{ current.targetValue }}</p>
        </div>
      </li>
      <li v-for="(goal, i) in later.slice(0, LATER_SHOWN)" :key="goal.id" class="nv-step">
        <span class="nv-step-num">{{ i + 2 }}</span>
        <button type="button" class="text-left text-[0.9rem] leading-tight" title="Work on this now" @click="$emit('focus', goal.id)">{{ goal.title }}</button>
      </li>
    </ol>
    <p v-if="later.length > LATER_SHOWN" class="nv-small nv-muted mt-1 text-center">and {{ later.length - LATER_SHOWN }} more</p>
  </section>
</template>

<script setup lang="ts">
import type { Goal } from '@/simulation/GoalsSystem'
import { LATER_SHOWN } from '@/stores/goalsStore'

defineProps<{ current: Goal | null; later: Goal[]; value: number; doneCount: number }>()
defineEmits<{ focus: [id: string] }>()

// Later goals listed; the rest are counted.
</script>
