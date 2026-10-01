<template>
  <!-- The land emptied: say what the player saw cause it, and let life go on -->
  <Modal :show="show" title="Ecosystem shift" :subtitle="subtitle" size="md" centered :closable="false">
    <p class="nv-small mt-2 text-center">No plants or living seed remain. The land will stay open until something arrives or you sow it.</p>
    <ul class="mt-3 grid gap-1.5">
      <li v-if="causes.length === 0" class="nv-small nv-muted text-center">The last plants faded without a clear cause.</li>
      <li v-for="cause in causes" :key="cause.text" class="nv-row text-sm">
        <span>{{ cause.text }}</span>
        <button v-if="cause.chunkId" type="button" class="nv-link flex-shrink-0" @click="$emit('inspect', cause.chunkId)">Inspect</button>
      </li>
    </ul>
    <div class="mt-3 flex justify-center">
      <button type="button" class="nv-btn px-5 py-1.5 text-sm font-bold" @click="$emit('continue')">Continue</button>
    </div>
  </Modal>
</template>

<script setup lang="ts">
import Modal from './Modal.vue'
import type { ShiftCause } from '@/game/shift'

defineProps<{ show: boolean; subtitle: string; causes: ShiftCause[] }>()
defineEmits<{ inspect: [chunkId: string]; continue: [] }>()
</script>
