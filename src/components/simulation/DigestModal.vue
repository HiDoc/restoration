<template>
  <Modal :show="!!digest" :title="digest?.title" :subtitle="subtitle" size="md" centered @close="$emit('close')">
    <ul v-if="digest" class="mt-3 grid gap-1.5">
      <li v-if="digest.lines.length === 0" class="nv-small nv-muted text-center">A quiet stretch: nothing notable changed.</li>
      <li v-for="line in digest.lines" :key="line.text" class="nv-row text-sm">
        <span class="flex items-center gap-2"><img :src="nv(DIGEST_ICONS[line.icon])" alt="" class="h-5 w-5 flex-shrink-0 object-contain" />{{ line.text }}</span>
        <button v-if="line.chunkId" type="button" class="nv-link flex-shrink-0" @click="$emit('inspect', line.chunkId)">Inspect</button>
      </li>
    </ul>
    <div class="mt-3 flex justify-center">
      <button type="button" class="nv-btn px-5 py-1.5 text-sm font-bold" @click="$emit('close')">Continue</button>
    </div>
  </Modal>
</template>

<script setup lang="ts">
import Modal from './Modal.vue'
import { nv } from './nouveauAssets'
import { DIGEST_ICONS } from '@/composables/useTimeLapse'
import type { DigestLine } from '@/game/digest'

/** What a week or a season changed, each line opening its hex. */
defineProps<{ digest: { title: string; lines: DigestLine[] } | null; subtitle: string }>()
defineEmits<{ close: []; inspect: [chunkId: string] }>()
</script>
