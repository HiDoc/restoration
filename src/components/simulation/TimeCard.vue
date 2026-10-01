<template>
  <section class="nv-panel p-3">
    <h3 class="nv-subheading">Time</h3>
    <div class="mt-1 grid grid-cols-3 gap-1">
      <button
        type="button"
        class="nv-btn nv-time-btn"
        :aria-label="running ? 'Pause' : 'Play, one day at a time'"
        :disabled="blocked"
        @click="$emit('toggle')"
      ><span aria-hidden="true">{{ running ? '❚❚' : '▶' }}</span>{{ running ? 'Pause' : 'Play' }}</button>
      <button type="button" class="nv-btn nv-time-btn" aria-label="Advance one week" :disabled="blocked" @click="$emit('advance', 'week')">
        <span aria-hidden="true">▶▶</span>Week
      </button>
      <button type="button" class="nv-btn nv-time-btn" aria-label="Advance to the next season" :disabled="blocked" @click="$emit('advance', 'season')">
        <span aria-hidden="true">▶▶▶</span>Season
      </button>
    </div>
    <p v-if="advancing" class="nv-small nv-muted mt-1 text-center" role="status">Time passes…</p>
    <input
      type="range"
      class="nv-range mt-2"
      min="-1"
      :max="frames.length - 1"
      :value="shown"
      :aria-label="shown === -1 ? 'Live view' : `History frame ${shown}`"
      @input="$emit('scrub', ($event.target as HTMLInputElement).valueAsNumber)"
    />
    <p class="nv-small nv-muted nv-nums text-center">{{ shown === -1 ? 'Live' : `Memory, day ${frames[shown]?.tick ?? ''}` }}</p>
  </section>
</template>

<script setup lang="ts">
/** Play and pause, a week or a season at once, and the slider back through the map's memory. */
defineProps<{ running: boolean; blocked: boolean; advancing: boolean; frames: Array<{ tick: number }>; shown: number }>()
defineEmits<{ toggle: []; advance: [span: 'week' | 'season']; scrub: [index: number] }>()
</script>
