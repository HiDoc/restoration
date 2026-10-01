<template>
  <aside class="goal-pin nv-panel" :class="{ 'goal-pin--passive': !told }" :aria-label="told ? `Learned: ${told.title}` : 'Current goal'" aria-live="polite">
    <template v-if="told">
      <p class="goal-pin-kicker">What you learned</p>
      <h3 class="nv-heading">{{ told.title }}</h3>
      <p class="nv-small mt-0.5">{{ told.lesson?.learned }}</p>
      <div class="mt-1.5 flex justify-end">
        <button type="button" class="nv-btn px-3" @click="$emit('next')">Next goal</button>
      </div>
    </template>
    <template v-else-if="goal">
      <p class="goal-pin-kicker">Goal</p>
      <h3 class="nv-heading">{{ goal.title }}</h3>
      <p class="nv-small mt-0.5">{{ goal.description }}</p>
      <p v-if="goal.targetValue > 1" class="nv-small nv-nums nv-muted mt-0.5">{{ Math.min(Math.round(value), goal.targetValue) }} / {{ goal.targetValue }}</p>
    </template>
    <p v-else class="nv-small">Every goal is done. The site is yours to tend.</p>
  </aside>
</template>

<script setup lang="ts">
import type { Goal } from '@/simulation/GoalsSystem'

defineProps<{ goal: Goal | null; value: number; told: Goal | null }>()
defineEmits<{ next: [] }>()
</script>

<style>
.goal-pin {
  position: absolute;
  z-index: 15;
  left: 0.75rem;
  top: 0.75rem;
  width: min(17rem, calc(100% - 1.5rem));
  padding: 0.55rem 0.75rem 0.6rem;
}
/* Showing only the goal, it lets taps through to the hexes under it. */
.goal-pin--passive { pointer-events: none; }
/* Clear of the hex card, which opens at the top right (on a phone it is a sheet at the bottom). */
@media (min-width: 768px) {
  .goal-pin { top: auto; bottom: 0.75rem; }
}
.goal-pin-kicker {
  font-size: 0.65rem;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--nv-brass-700);
}

/* The control the current goal needs: a pulsing brass ring. */
.nv-pointer {
  outline: 2px solid #e2c26a;
  outline-offset: 2px;
  animation: nv-pointer-pulse 1.6s ease-in-out infinite;
}
@keyframes nv-pointer-pulse {
  0%, 100% { box-shadow: 0 0 0 0 rgba(226, 194, 106, 0.7); }
  50% { box-shadow: 0 0 0 7px rgba(226, 194, 106, 0); }
}
@media (prefers-reduced-motion: reduce) {
  .nv-pointer { animation: none; }
}
</style>
