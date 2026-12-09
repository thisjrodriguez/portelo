<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { store } from "../lib/store";
import { badgeText } from "../lib/unread";
import type { Service } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const emit = defineEmits<{
  add: [];
  edit: [service: Service];
  remove: [service: Service];
  renameWorkspace: [];
}>();

const COLLAPSED_KEY = "portelo.sidebarCollapsed";

const collapsed = ref(localStorage.getItem(COLLAPSED_KEY) === "1");
const menuFor = ref<string | null>(null);
/** Fixed position of the options menu, so the scrolling list does not clip it. */
const menuPosition = ref<{ left: number; top: number } | null>(null);
const MENU_MARGIN = 8;
const dragging = ref<string | null>(null);
const dropTarget = ref<string | null>(null);

function host(url: string) {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

function unreadCount(id: string): string | null {
  const count = store.unreadOf(id);
  return count > 0 ? badgeText(count) : null;
}

function statusOf(id: string) {
  return store.state.views[id]?.state ?? null;
}

function toggleCollapsed() {
  menuFor.value = null;
  collapsed.value = !collapsed.value;
  localStorage.setItem(COLLAPSED_KEY, collapsed.value ? "1" : "0");
}

/**
 * Opens the options menu of a service next to its row: beside it when
 * folded, below it otherwise, or above it when there is no room below.
 */
async function toggleMenu(id: string, event?: MouseEvent) {
  if (menuFor.value === id) {
    menuFor.value = null;
    return;
  }
  const row = (event?.currentTarget as HTMLElement | undefined)?.closest("li")?.getBoundingClientRect();
  menuPosition.value = row
    ? collapsed.value
      ? { left: row.right + MENU_MARGIN, top: row.top }
      : { left: row.left, top: row.bottom + 4 }
    : null;
  menuFor.value = id;
  await nextTick();
  const menu = document.querySelector<HTMLElement>("[role=menu][data-service-menu]");
  const position = menuPosition.value;
  if (!menu || !row || !position) return;
  const height = menu.offsetHeight;
  const bottom = window.innerHeight - MENU_MARGIN;
  if (position.top + height <= bottom) return;
  const top = collapsed.value ? bottom - height : row.top - height - 4;
  menuPosition.value = { left: position.left, top: Math.max(MENU_MARGIN, top) };
}

// When folded, the options menu sticks out over the content area, where the
// native service webview would cover it: hide the webview while it is open.
const menuOverContent = computed(() => collapsed.value && menuFor.value !== null);
watch(menuOverContent, (open) => void (open ? store.pushOverlay() : store.popOverlay()));

function closeMenu(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element && target.closest("[data-service-menu]"))) menuFor.value = null;
}

async function menuAction(action: () => unknown) {
  menuFor.value = null;
  await action();
}

function onDragStart(event: DragEvent, id: string) {
  dragging.value = id;
  store.state.drag = { kind: "service", id };
  event.dataTransfer?.setData("text/plain", id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

async function onDrop(targetId: string) {
  const source = dragging.value;
  dragging.value = dropTarget.value = null;
  store.state.drag = null;
  if (!source || source === targetId) return;
  const ids = store.workspaceServices.value.map((s) => s.id);
  const from = ids.indexOf(source);
  const to = ids.indexOf(targetId);
  ids.splice(to, 0, ...ids.splice(from, 1));
  await store.reorder(ids);
}

onMounted(() => window.addEventListener("mousedown", closeMenu));
onBeforeUnmount(() => {
  window.removeEventListener("mousedown", closeMenu);
  if (menuOverContent.value) void store.popOverlay();
});
</script>

<template>
  <aside
    class="flex shrink-0 flex-col bg-navy-800 text-navy-200"
    :class="collapsed ? 'w-[64px]' : 'w-[256px]'"
    :aria-label="collapsed ? t('Servicios (plegado)') : t('Servicios')"
  >
    <header class="flex h-14 items-center" :class="collapsed ? 'justify-center' : 'justify-between gap-2 pl-4 pr-2'">
      <button
        v-if="!collapsed"
        class="group flex min-w-0 items-center gap-2 rounded-lg py-1 text-left"
        :title="t('Renombrar espacio')"
        @click="emit('renameWorkspace')"
      >
        <img
          v-if="store.selectedWorkspace.value && store.state.workspaceLogos[store.selectedWorkspace.value.id]"
          :src="store.state.workspaceLogos[store.selectedWorkspace.value.id]"
          alt=""
          class="size-6 shrink-0 rounded-md bg-white object-contain p-0.5"
        />
        <span class="truncate font-display text-base font-semibold text-white">{{ store.selectedWorkspace.value?.name }}</span>
        <AppIcon name="edit" :size="14" class="shrink-0 text-navy-300 opacity-0 transition-opacity group-hover:opacity-100" />
      </button>
      <button
        class="shrink-0 rounded-lg p-1.5 text-navy-300 hover:bg-navy-700 hover:text-white"
        :title="collapsed ? t('Desplegar servicios') : t('Plegar servicios')"
        :aria-label="collapsed ? t('Desplegar servicios') : t('Plegar servicios')"
        :aria-expanded="!collapsed"
        @click="toggleCollapsed"
      >
        <AppIcon :name="collapsed ? 'expand' : 'collapse'" :size="16" />
      </button>
    </header>

    <ul class="flex-1 space-y-0.5 overflow-y-auto pb-2" @scroll="menuFor = null" :class="collapsed ? 'px-1.5' : 'px-2'" :aria-label="t('Servicios')">
      <li
        v-for="service in store.workspaceServices.value"
        :key="service.id"
        class="relative"
        draggable="true"
        @dragstart="onDragStart($event, service.id)"
        @dragover.prevent="dropTarget = service.id"
        @dragleave="dropTarget = dropTarget === service.id ? null : dropTarget"
        @drop.prevent="onDrop(service.id)"
        @dragend="(dragging = dropTarget = null), (store.state.drag = null)"
        @contextmenu.prevent="toggleMenu(service.id, $event)"
      >
        <div
          class="group flex items-center rounded-xl py-2 transition-colors"
          :class="[
            collapsed ? 'justify-center px-0' : 'gap-3 px-2',
            service.id === store.activeServiceId.value ? 'bg-navy-700 text-white shadow-[inset_3px_0_0_var(--color-sea)]' : 'hover:bg-navy-700/50',
            dropTarget === service.id && dragging !== service.id ? 'ring-2 ring-sea' : '',
            dragging === service.id ? 'opacity-50' : '',
          ]"
        >
          <button
            class="flex min-w-0 items-center gap-3 text-left"
            :class="[collapsed ? '' : 'flex-1', service.disabled ? 'opacity-50' : '']"
            :data-disabled="service.disabled ? 'true' : undefined"
            :title="collapsed ? t('{name} · {host} (clic derecho: opciones)', { name: service.name, host: host(service.url) }) : undefined"
            :aria-label="collapsed ? service.name : undefined"
            @click="store.selectService(service.id)"
          >
            <span class="relative">
              <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" />
              <span
                v-if="statusOf(service.id)"
                class="absolute -bottom-0.5 -right-0.5 size-3 rounded-full ring-2 ring-navy-800"
                :class="{
                  'bg-sea': statusOf(service.id) === 'loaded',
                  'animate-pulse bg-navy-300': statusOf(service.id) === 'loading',
                  'bg-clay-300': statusOf(service.id) === 'failed',
                }"
                :title="
                  statusOf(service.id) === 'failed'
                    ? t('Error de carga')
                    : statusOf(service.id) === 'loading'
                      ? t('Cargando')
                      : t('Cargado en memoria')
                "
              />
              <span
                v-if="collapsed && unreadCount(service.id)"
                class="absolute -right-1.5 -top-1.5 min-w-4 rounded-full bg-sea px-1 text-center text-[10px] font-semibold leading-4 text-navy-950 ring-2 ring-navy-800"
              >
                {{ unreadCount(service.id) }}
              </span>
            </span>
            <template v-if="!collapsed">
              <span class="min-w-0 flex-1">
                <span class="flex items-center gap-1 truncate text-sm font-medium">
                  <span class="truncate">{{ service.name }}</span>
                  <AppIcon
                    v-if="service.audioMuted"
                    name="volumeOff"
                    :size="13"
                    class="shrink-0 text-navy-300"
                    role="img"
                    :aria-label="t('Sonido silenciado')"
                  />
                  <AppIcon
                    v-if="service.muted"
                    name="bellOff"
                    :size="13"
                    class="shrink-0 text-navy-300"
                    role="img"
                    :aria-label="t('Notificaciones silenciadas')"
                  />
                </span>
                <span class="block truncate text-xs text-navy-300">{{ host(service.url) }}</span>
              </span>
              <span
                v-if="unreadCount(service.id)"
                class="rounded-full bg-sea px-1.5 py-0.5 text-[10px] font-semibold text-navy-950"
                :title="t('{n} sin leer', { n: unreadCount(service.id) ?? '' })"
              >
                {{ unreadCount(service.id) }}
              </span>
            </template>
          </button>
          <button
            v-if="!collapsed"
            data-service-menu
            class="rounded-lg p-1 text-navy-300 opacity-0 transition-opacity hover:bg-navy-600 hover:text-white group-hover:opacity-100 focus:opacity-100"
            :class="{ 'opacity-100': menuFor === service.id }"
            :aria-label="t('Opciones de {name}', { name: service.name })"
            @click="toggleMenu(service.id, $event)"
          >
            <AppIcon name="more" />
          </button>
        </div>

        <div
          v-if="menuFor === service.id"
          data-service-menu
          class="z-20 w-60 overflow-hidden rounded-xl bg-surface surface py-1 text-sm text-ink shadow-lg ring-1 ring-navy-900/10"
          :class="menuPosition ? 'fixed' : 'absolute right-1 top-11'"
          :style="menuPosition ? { left: `${menuPosition.left}px`, top: `${menuPosition.top}px` } : undefined"
          role="menu"
        >
          <div v-if="collapsed" class="border-b border-mist-200 px-3 pb-2 pt-1.5">
            <div class="truncate font-medium text-navy-900">{{ service.name }}</div>
            <div class="truncate text-xs text-mist-400">{{ host(service.url) }}</div>
          </div>
          <button class="menu-item" role="menuitem" @click="menuAction(() => emit('edit', service))">
            <AppIcon name="edit" :size="16" /> {{ t("Editar") }}
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(service.id, -1))">
            <AppIcon name="up" :size="16" /> {{ t("Subir") }}
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(service.id, 1))">
            <AppIcon name="down" :size="16" /> {{ t("Bajar") }}
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.setMuted(service.id, !service.muted))">
            <AppIcon :name="service.muted ? 'bell' : 'bellOff'" :size="16" />
            {{ service.muted ? t("Activar notificaciones") : t("Silenciar notificaciones") }}
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.setAudioMuted(service.id, !service.audioMuted))">
            <AppIcon :name="service.audioMuted ? 'volume' : 'volumeOff'" :size="16" />
            {{ service.audioMuted ? t("Activar sonido") : t("Silenciar sonido") }}
          </button>
          <button
            class="menu-item"
            role="menuitemcheckbox"
            :aria-checked="service.keepLoaded ? 'true' : 'false'"
            :title="t('No se descarga aunque pase tiempo sin usarlo, así sigue avisando')"
            @click="menuAction(() => store.setKeepLoaded(service.id, !service.keepLoaded))"
          >
            <AppIcon name="pin" :size="16" />
            <span class="flex-1 text-left">{{ t("Mantener siempre cargado") }}</span>
            <AppIcon v-if="service.keepLoaded" name="check" :size="14" class="text-sea-deep" />
          </button>
          <button
            v-if="statusOf(service.id)"
            class="menu-item"
            role="menuitem"
            @click="menuAction(() => store.unload(service.id))"
          >
            <AppIcon name="power" :size="16" /> {{ t("Descargar vista") }}
          </button>
          <button
            class="menu-item"
            role="menuitem"
            :title="service.disabled ? undefined : t('Deja de cargarse y de avisar, sin perder la sesión')"
            @click="menuAction(() => store.setDisabled(service.id, !service.disabled))"
          >
            <AppIcon name="block" :size="16" /> {{ service.disabled ? t("Activar servicio") : t("Desactivar servicio") }}
          </button>
          <button class="menu-item text-clay" role="menuitem" @click="menuAction(() => emit('remove', service))">
            <AppIcon name="trash" :size="16" /> {{ t("Eliminar…") }}
          </button>
        </div>
      </li>
    </ul>

    <div :class="collapsed ? 'p-2' : 'p-3'">
      <button
        class="flex w-full items-center justify-center gap-2 rounded-lg py-2.5 text-sm font-semibold text-navy-200 ring-1 ring-navy-600 ring-inset hover:text-white hover:ring-sea"
        :title="collapsed ? t('Añadir servicio') : undefined"
        :aria-label="collapsed ? t('Añadir servicio') : undefined"
        @click="emit('add')"
      >
        <AppIcon name="plus" :size="16" /><span v-if="!collapsed">{{ t("Añadir servicio") }}</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
@reference "../style.css";

.menu-item {
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-mist-100;
}
</style>
