<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { store } from "../lib/store";
import { badgeText } from "../lib/unread";
import type { Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";
import WorkspaceTile from "./WorkspaceTile.vue";

const emit = defineEmits<{ create: []; edit: [workspace: Workspace]; remove: [workspace: Workspace]; settings: [] }>();

const menu = ref<{ workspace: Workspace; left: number; top: number } | null>(null);
const MENU_HEIGHT = 190;

/** Workspace under the pointer while dragging a workspace or a service. */
const dropTarget = ref<string | null>(null);

function onDragStart(event: DragEvent, id: string) {
  store.state.drag = { kind: "workspace", id };
  event.dataTransfer?.setData("text/plain", id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

function onDragOver(id: string) {
  const drag = store.state.drag;
  if (!drag || (drag.kind === "workspace" && drag.id === id)) return;
  // A service already in this workspace has nowhere to go.
  if (drag.kind === "service" && store.servicesOf(id).some((s) => s.id === drag.id)) return;
  dropTarget.value = id;
}

async function onDrop(targetId: string) {
  const drag = store.state.drag;
  store.state.drag = null;
  dropTarget.value = null;
  if (!drag) return;
  if (drag.kind === "service") {
    await store.moveServiceToWorkspace(drag.id, targetId);
    return;
  }
  if (drag.id === targetId) return;
  const ids = store.workspaces.value.map((w) => w.id);
  const from = ids.indexOf(drag.id);
  const to = ids.indexOf(targetId);
  ids.splice(to, 0, ...ids.splice(from, 1));
  await store.reorderWorkspaces(ids);
}

function moveFromMenu(offset: number) {
  const workspace = menu.value?.workspace;
  menu.value = null;
  if (workspace) void store.moveWorkspace(workspace.id, offset);
}

function openMenu(event: MouseEvent, workspace: Workspace) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menu.value = {
    workspace,
    left: rect.right + 8,
    top: Math.max(8, Math.min(rect.top, window.innerHeight - MENU_HEIGHT)),
  };
}

function closeMenu(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element && target.closest("[data-workspace-menu]"))) menu.value = null;
}

function act(kind: "edit" | "remove") {
  const workspace = menu.value?.workspace;
  menu.value = null;
  if (!workspace) return;
  if (kind === "edit") emit("edit", workspace);
  else emit("remove", workspace);
}

// The menu can reach over the content area, where the native service webview
// would cover it: hide the webview while it is open.
const menuOpen = computed(() => menu.value !== null);
watch(menuOpen, (open) => void (open ? store.pushOverlay() : store.popOverlay()));

onMounted(() => window.addEventListener("mousedown", closeMenu));
onBeforeUnmount(() => {
  window.removeEventListener("mousedown", closeMenu);
  if (menuOpen.value) void store.popOverlay();
});
</script>

<template>
  <nav class="flex w-[72px] shrink-0 flex-col items-center gap-3 bg-navy-900 py-3" :aria-label="t('Espacios de trabajo')">
    <div class="mb-1 flex size-11 items-center justify-center" title="Portelo">
      <BrandMark :size="36" on-dark />
    </div>
    <button
      v-for="ws in store.workspaces.value"
      :key="ws.id"
      class="group relative rounded-xl"
      :title="t('{name} (arrastra para ordenar; clic derecho: más opciones)', { name: ws.name })"
      :aria-label="ws.name"
      :aria-current="ws.id === store.selectedWorkspaceId.value ? 'true' : undefined"
      :data-drop-target="dropTarget === ws.id ? 'true' : undefined"
      draggable="true"
      @click="store.selectWorkspace(ws.id)"
      @contextmenu.prevent="openMenu($event, ws)"
      @dragstart="onDragStart($event, ws.id)"
      @dragover.prevent="onDragOver(ws.id)"
      @dragleave="dropTarget = dropTarget === ws.id ? null : dropTarget"
      @drop.prevent="onDrop(ws.id)"
      @dragend="(store.state.drag = null), (dropTarget = null)"
    >
      <span
        v-if="ws.id === store.selectedWorkspaceId.value"
        class="absolute -left-3.5 top-1/2 h-5 w-1 -translate-y-1/2 rounded-r-full bg-sea"
        aria-hidden="true"
      />
      <WorkspaceTile
        :name="ws.name"
        :logo="store.state.workspaceLogos[ws.id]"
        class="transition-[background-color,color,box-shadow,transform]"
        :class="[
          ws.id === store.selectedWorkspaceId.value
            ? 'bg-sea text-navy-950 ring-2 ring-sea ring-offset-2 ring-offset-navy-900'
            : 'bg-navy-700 text-white group-hover:bg-navy-600',
          dropTarget === ws.id ? 'scale-110 !ring-2 !ring-sea-foam' : '',
          store.state.drag?.kind === 'workspace' && store.state.drag.id === ws.id ? 'opacity-50' : '',
        ]"
      />
      <span
        v-if="store.unreadOfWorkspace(ws.id) > 0"
        class="absolute -right-1.5 -top-1.5 min-w-[18px] rounded-full bg-sea px-1 text-center text-[10px] font-semibold leading-[18px] text-navy-950 ring-2 ring-navy-900"
        :title="t('{n} sin leer', { n: store.unreadOfWorkspace(ws.id) })"
      >
        {{ badgeText(store.unreadOfWorkspace(ws.id)) }}
      </span>
    </button>
    <button
      class="flex size-11 items-center justify-center rounded-xl text-navy-300 ring-1 ring-navy-600 ring-inset hover:text-sea hover:ring-sea"
      :title="t('Nuevo espacio de trabajo')"
      :aria-label="t('Nuevo espacio de trabajo')"
      @click="emit('create')"
    >
      <AppIcon name="plus" />
    </button>
    <button
      class="mt-auto flex size-11 items-center justify-center rounded-xl transition-colors"
      :class="store.state.config?.doNotDisturb ? 'bg-clay/90 text-white hover:bg-clay' : 'text-navy-300 hover:bg-navy-700 hover:text-white'"
      :title="store.state.config?.doNotDisturb ? t('No molestar: activado. Las notificaciones están silenciadas.') : t('No molestar: desactivado')"
      :aria-label="t('No molestar')"
      :aria-pressed="store.state.config?.doNotDisturb ? 'true' : 'false'"
      @click="store.setDoNotDisturb(!store.state.config?.doNotDisturb)"
    >
      <AppIcon :name="store.state.config?.doNotDisturb ? 'bellOff' : 'bell'" />
    </button>
    <button
      class="flex size-11 items-center justify-center rounded-xl text-navy-300 transition-colors hover:bg-navy-700 hover:text-white"
      :title="t('Ajustes')"
      :aria-label="t('Ajustes')"
      @click="emit('settings')"
    >
      <AppIcon name="settings" />
    </button>

    <div
      v-if="menu"
      data-workspace-menu
      class="fixed z-30 w-52 overflow-hidden rounded-xl bg-surface surface py-1 text-sm text-ink shadow-lg ring-1 ring-navy-900/10"
      :style="{ left: `${menu.left}px`, top: `${menu.top}px` }"
      role="menu"
    >
      <div class="truncate border-b border-mist-200 px-3 pb-2 pt-1.5 font-medium text-navy-900">{{ menu.workspace.name }}</div>
      <button class="menu-item" role="menuitem" @click="act('edit')"><AppIcon name="edit" :size="16" /> {{ t("Editar") }}</button>
      <button
        class="menu-item disabled:cursor-not-allowed disabled:text-mist-400"
        role="menuitem"
        :disabled="store.workspaces.value[0]?.id === menu.workspace.id"
        @click="moveFromMenu(-1)"
      >
        <AppIcon name="up" :size="16" /> {{ t("Subir") }}
      </button>
      <button
        class="menu-item disabled:cursor-not-allowed disabled:text-mist-400"
        role="menuitem"
        :disabled="store.workspaces.value.at(-1)?.id === menu.workspace.id"
        @click="moveFromMenu(1)"
      >
        <AppIcon name="down" :size="16" /> {{ t("Bajar") }}
      </button>
      <button
        class="menu-item text-clay disabled:cursor-not-allowed disabled:text-mist-400"
        role="menuitem"
        :disabled="store.workspaces.value.length <= 1"
        :title="store.workspaces.value.length <= 1 ? t('Debe quedar al menos un espacio') : ''"
        @click="act('remove')"
      >
        <AppIcon name="trash" :size="16" /> {{ t("Eliminar…") }}
      </button>
    </div>
  </nav>
</template>

<style scoped>
@reference "../style.css";

.menu-item {
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-mist-100 disabled:hover:bg-transparent;
}
</style>
