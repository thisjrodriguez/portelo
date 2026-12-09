<script setup lang="ts">
import { computed } from "vue";

/**
 * Square tile of a workspace: its logo on a white ground (so transparent or
 * dark logos stay visible) or, without one, its initials.
 */
const props = defineProps<{ name: string; logo?: string | null }>();

const initials = computed(() => {
  const words = props.name.trim().split(/\s+/).filter(Boolean);
  const letters = words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : props.name.trim().slice(0, 2);
  return letters.toUpperCase();
});
</script>

<template>
  <span
    v-if="logo"
    class="flex size-11 shrink-0 items-center justify-center overflow-hidden rounded-xl !bg-white p-1.5"
  >
    <img :src="logo" alt="" class="size-full object-contain" draggable="false" />
  </span>
  <span v-else class="flex size-11 shrink-0 items-center justify-center rounded-xl font-display text-[15px] font-semibold">
    {{ initials }}
  </span>
</template>
