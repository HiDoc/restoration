<template>
  <!-- Discoveries: brief, non-blocking notes as the player learns something new -->
  <ol class="nouveau-toasts pointer-events-none fixed bottom-24 left-1/2 z-[60] grid -translate-x-1/2 gap-1.5" aria-live="polite">
    <li v-for="toast in toasts" :key="toast.id" class="nv-panel nv-small text-[#2b2118] shadow-lg">
      <button v-if="toast.opens" type="button" class="pointer-events-auto flex items-center gap-2 px-3 py-1.5 text-left" :title="toast.opens === 'journal' ? 'Open the Journal' : 'Open the Codex'" @click="$emit('open', toast.opens)">
        <img :src="nv(toast.icon)" alt="" class="h-5 w-5" />{{ toast.text }}
      </button>
      <span v-else class="flex items-center gap-2 px-3 py-1.5"><img :src="nv(toast.icon)" alt="" class="h-5 w-5" />{{ toast.text }}</span>
    </li>
  </ol>
</template>

<script setup lang="ts">
import { nv } from './nouveauAssets'
import type { Toast, ToastOpens } from '@/composables/useToasts'

defineProps<{ toasts: Toast[] }>()
defineEmits<{ open: [opens: ToastOpens] }>()
</script>
