<template>
  <section class="event-log-container nv-panel p-3">
    <div class="flex items-center justify-between">
      <h2 class="nv-heading">Recent Events</h2>
      <button type="button" class="nv-link" @click="$emit('more')">{{ showAll ? '← Less' : 'See All →' }}</button>
    </div>
    <ul class="mt-1.5 grid">
      <li v-if="events.length === 0" class="nv-small nv-muted">No events yet. Press play to start the season.</li>
      <li v-for="event in events" :key="event.id" class="nv-row items-start py-1 text-[0.8rem]">
        <img :src="nv(eventIcon(event.message))" alt="" class="mt-0.5 h-5 w-5 flex-shrink-0 object-contain" />
        <span class="min-w-0 flex-1 leading-snug">{{ event.message }}</span>
        <span class="nv-muted nv-nums flex-shrink-0">Day {{ event.tick }}</span>
      </li>
    </ul>
  </section>
</template>

<script setup lang="ts">
import { nv } from './nouveauAssets'
import { eventIcon } from '@/composables/useEventFeed'

defineProps<{ events: Array<{ id: number; message: string; tick: number }>; showAll: boolean }>()
defineEmits<{ more: [] }>()
</script>
