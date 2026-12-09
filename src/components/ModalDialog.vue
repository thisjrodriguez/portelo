<script setup lang="ts">
import { t } from "../lib/i18n";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

defineProps<{ title: string; size?: "md" | "lg" | "xl" }>();
const emit = defineEmits<{ close: [] }>();
const panel = ref<HTMLElement | null>(null);

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

// Service webviews are native views drawn above this page: hide them while
// the dialog is open so it is not covered.
onMounted(() => {
  void store.pushOverlay();
  window.addEventListener("keydown", onKey);
  panel.value?.querySelector<HTMLElement>("input, select, button.primary")?.focus();
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKey);
  void store.popOverlay();
});
</script>

<template>
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-navy-950/45 p-6" @mousedown.self="emit('close')">
    <section
      ref="panel"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      class="w-full surface rounded-2xl bg-surface shadow-xl ring-1 ring-navy-900/10"
      :class="{ md: 'max-w-md', lg: 'max-w-lg', xl: 'max-w-2xl' }[size ?? 'md']"
    >
      <header class="flex items-center justify-between px-6 pt-5">
        <h2 class="text-lg font-semibold tracking-tight text-navy-900">{{ title }}</h2>
        <button class="rounded-lg p-1 text-mist-400 hover:bg-mist-100 hover:text-navy-900" :aria-label="t('Cerrar')" @click="emit('close')">
          <AppIcon name="close" />
        </button>
      </header>
      <!-- The scroll padding keeps focused and scrolled-to fields clear of a sticky button row. -->
      <div class="max-h-[calc(100vh-7rem)] scroll-pb-24 overflow-y-auto px-6 pb-6 pt-4">
        <slot />
      </div>
    </section>
  </div>
</template>
