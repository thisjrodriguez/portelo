<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, ref, watch } from "vue";
import { searchServices } from "../lib/quickSwitch";
import { store } from "../lib/store";
import ModalDialog from "./ModalDialog.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const emit = defineEmits<{ close: [] }>();

const query = ref("");
const selected = ref(0);
const results = computed(() =>
  searchServices(store.state.config?.services ?? [], store.workspaces.value, query.value),
);
watch(query, () => (selected.value = 0));

function move(offset: number) {
  const count = results.value.length;
  if (count) selected.value = (selected.value + offset + count) % count;
}

async function open(index = selected.value) {
  const entry = results.value[index];
  if (!entry) return;
  emit("close");
  await store.selectService(entry.service.id);
}
</script>

<template>
  <ModalDialog :title="t('Ir a un servicio')" @close="emit('close')">
    <input
      v-model="query"
      type="text"
      :placeholder="t('Nombre, dirección o espacio…')"
      :aria-label="t('Buscar servicio')"
      role="combobox"
      aria-controls="quick-switch-results"
      aria-expanded="true"
      :aria-activedescendant="results.length ? `quick-switch-${selected}` : undefined"
      class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
      @keydown.down.prevent="move(1)"
      @keydown.up.prevent="move(-1)"
      @keydown.enter.prevent="open()"
    />
    <ul id="quick-switch-results" role="listbox" class="mt-3 max-h-[50vh] space-y-0.5 overflow-y-auto">
      <li
        v-for="(entry, index) in results"
        :id="`quick-switch-${index}`"
        :key="entry.service.id"
        role="option"
        :aria-selected="index === selected ? 'true' : 'false'"
        class="flex cursor-pointer items-center gap-3 rounded-xl px-2.5 py-2"
        :class="index === selected ? 'bg-sea-foam' : 'hover:bg-mist-100'"
        @mousemove="selected = index"
        @click="open(index)"
      >
        <ServiceAvatar
          :id="entry.service.id"
          :name="entry.service.name"
          :catalog-id="entry.service.catalogId"
          size="sm"
          :class="{ 'opacity-50': entry.service.disabled }"
        />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm font-medium text-navy-900">{{ entry.service.name }}</span>
          <span class="block truncate text-xs text-mist-400">
            {{ entry.workspace?.name }}{{ entry.service.disabled ? ` · ${t("desactivado")}` : "" }}
          </span>
        </span>
        <span v-if="store.unreadOf(entry.service.id)" class="rounded-full bg-sea px-1.5 py-0.5 text-[10px] font-semibold text-navy-950">
          {{ store.unreadOf(entry.service.id) }}
        </span>
      </li>
    </ul>
    <p v-if="!results.length" class="py-4 text-center text-sm text-navy-700">{{ t("Ningún servicio coincide con «{query}».", { query }) }}</p>
  </ModalDialog>
</template>
