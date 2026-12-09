<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api } from "../lib/api";
import { localeTag, t } from "../lib/i18n";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { ImportSummary, Language, MemoryUsage, SensitiveOption, Theme } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const emit = defineEmits<{ close: [] }>();

const THEMES = computed<{ value: Theme; label: string }[]>(() => [
  { value: "system", label: t("Como el sistema") },
  { value: "light", label: t("Claro") },
  { value: "dark", label: t("Oscuro") },
]);
// Language names are written in their own language.
const LANGUAGES = computed<{ value: Language | null; label: string }[]>(() => [
  { value: null, label: t("Como el sistema") },
  { value: "es", label: "Español" },
  { value: "en", label: "English" },
]);
const UNLOAD_CHOICES = computed<{ value: number | null; label: string }[]>(() => [
  { value: null, label: t("Nunca") },
  { value: 15, label: t("Tras {n} minutos sin usarlas", { n: 15 }) },
  { value: 30, label: t("Tras {n} minutos sin usarlas", { n: 30 }) },
  { value: 60, label: t("Tras 1 hora sin usarlas") },
  { value: 120, label: t("Tras {n} horas sin usarlas", { n: 2 }) },
]);

const config = store.state.config;
const theme = ref<Theme>(config?.theme ?? "system");
const language = ref<Language | null>(config?.language ?? null);
const unloadAfter = ref<number | null>(config?.unloadAfterMinutes ?? null);
const routeLinks = ref(config?.routeLinks ?? true);
const launchAtLogin = ref(config?.launchAtLogin ?? false);
const checkUpdates = ref(config?.checkUpdates ?? true);
const updates = computed(() => store.state.updates);
/** Result of "check now": a message, or null before checking. */
const updateCheck = ref<string | null>(null);
const checking = ref(false);

async function checkNow() {
  checking.value = true;
  try {
    const update = await store.checkForUpdates();
    updateCheck.value = update
      ? t("Portelo {version} está disponible.", { version: update.version })
      : t("Tienes la última versión.");
  } catch (e) {
    updateCheck.value = errorMessage(e);
  } finally {
    checking.value = false;
  }
}
// Keep a value stored by hand (or an older version) selectable.
const unloadChoices = computed(() =>
  UNLOAD_CHOICES.value.some((c) => c.value === unloadAfter.value)
    ? UNLOAD_CHOICES.value
    : [...UNLOAD_CHOICES.value, { value: unloadAfter.value, label: t("Tras {n} minutos sin usarlas", { n: unloadAfter.value ?? 0 }) }],
);
const error = ref<string | null>(null);
const busy = ref(false);

/** Larger files are not Portelo exports (the backend refuses them too). */
const MAX_IMPORT_BYTES = 32 * 1024 * 1024;
const importInput = ref<HTMLInputElement | null>(null);
/** Message of the last export or import, or why it failed. */
const backupMessage = ref<{ text: string; failed: boolean } | null>(null);
/** File chosen for import and what it would add, while it waits for an answer. */
const pendingImport = ref<{ content: string; summary: ImportSummary } | null>(null);
const importSettings = ref(false);
const keepSensitive = ref(false);

function describeSensitive(option: SensitiveOption): string {
  switch (option.kind) {
    case "certificate":
      return t("{service}: confía en el certificado de {host} con la huella {fingerprint}", option);
    case "media":
      return t("{service}: usa el micrófono y la cámara sin preguntar en {origin}", option);
    case "proxy":
      return t("{service}: navega a través del proxy {proxy}", option);
  }
}
const backupBusy = ref(false);

async function exportConfig() {
  backupBusy.value = true;
  try {
    const path = await store.exportConfig();
    backupMessage.value = { text: t("Guardada en {path}", { path }), failed: false };
  } catch (e) {
    backupMessage.value = { text: errorMessage(e), failed: true };
  } finally {
    backupBusy.value = false;
  }
}

async function pickImport(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  backupMessage.value = null;
  pendingImport.value = null;
  if (file.size > MAX_IMPORT_BYTES) {
    backupMessage.value = { text: t("El fichero no es una exportación de Portelo válida."), failed: true };
    return;
  }
  try {
    const content = await file.text();
    pendingImport.value = { content, summary: await store.previewImport(content) };
    importSettings.value = false;
    keepSensitive.value = false;
  } catch (e) {
    backupMessage.value = { text: errorMessage(e), failed: true };
  }
}

async function confirmImport() {
  const pending = pendingImport.value;
  if (!pending) return;
  backupBusy.value = true;
  try {
    const summary = await store.importConfig(pending.content, importSettings.value, keepSensitive.value);
    pendingImport.value = null;
    // The form shows what is stored now, so saving it keeps the imported settings.
    const config = store.state.config;
    if (config) {
      theme.value = config.theme ?? "system";
      language.value = config.language ?? null;
      unloadAfter.value = config.unloadAfterMinutes ?? null;
      routeLinks.value = config.routeLinks ?? true;
    }
    backupMessage.value = {
      text:
        summary.services === 0
          ? t("No había nada nuevo que importar.")
          : t("Servicios importados: {n}. Tendrás que iniciar sesión en ellos.", { n: summary.services }),
      failed: false,
    };
  } catch (e) {
    backupMessage.value = { text: errorMessage(e), failed: true };
  } finally {
    backupBusy.value = false;
  }
}

const memory = ref<MemoryUsage | null>(null);
const unloadedNow = ref<number | null>(null);
const loadedViews = computed(() => Object.keys(store.state.views).length);

function formatBytes(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return mb >= 1024 ? `${(mb / 1024).toLocaleString(localeTag(), { maximumFractionDigits: 1 })} GB` : `${Math.round(mb)} MB`;
}

async function refreshMemory() {
  memory.value = await api.getMemoryUsage().catch(() => null);
}

async function unloadNow() {
  unloadedNow.value = await store.unloadIdleNow();
  await refreshMemory();
}

async function submit() {
  error.value = null;
  busy.value = true;
  try {
    await store.updateSettings({
      theme: theme.value,
      unloadAfterMinutes: unloadAfter.value,
      routeLinks: routeLinks.value,
      language: language.value,
      launchAtLogin: launchAtLogin.value,
      checkUpdates: checkUpdates.value,
    });
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

onMounted(refreshMemory);
</script>

<template>
  <ModalDialog :title="t('Ajustes')" @close="emit('close')">
    <form class="space-y-5" @submit.prevent="submit">
      <fieldset>
        <legend class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Apariencia") }}</legend>
        <div class="grid grid-cols-3 gap-2">
          <label
            v-for="option in THEMES"
            :key="option.value"
            class="flex cursor-pointer items-center justify-center rounded-xl px-3 py-2 text-sm ring-1 transition-colors"
            :class="theme === option.value ? 'bg-sea-foam font-medium text-navy-900 ring-sea' : 'text-navy-700 ring-mist-200 hover:bg-mist-100'"
          >
            <input v-model="theme" type="radio" name="theme" :value="option.value" class="sr-only" />
            {{ option.label }}
          </label>
        </div>
        <p class="mt-1 text-xs text-mist-400">{{ t("Las webs que lo admiten también cambian a su modo oscuro.") }}</p>
      </fieldset>

      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Idioma") }}</span>
        <select
          v-model="language"
          data-field="language"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        >
          <option v-for="choice in LANGUAGES" :key="String(choice.value)" :value="choice.value">{{ choice.label }}</option>
        </select>
      </label>

      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Descargar las vistas ocultas") }}</span>
        <select
          v-model="unloadAfter"
          data-field="unload"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        >
          <option v-for="choice in unloadChoices" :key="String(choice.value)" :value="choice.value">{{ choice.label }}</option>
        </select>
        <span class="mt-1 block text-xs text-mist-400">
          {{
            t(
              "Libera memoria sin cerrar la sesión: la vista se vuelve a cargar al abrirla. Mientras está descargado, un servicio no avisa de nada; usa «Mantener siempre cargado» en su menú para los que necesites.",
            )
          }}
        </span>
      </label>

      <label class="flex items-start gap-3">
        <input v-model="routeLinks" type="checkbox" data-field="route-links" class="mt-1 size-4 accent-sea-deep" />
        <span>
          <span class="block text-sm font-medium text-navy-800">{{ t("Abrir en Portelo los enlaces a otros servicios") }}</span>
          <span class="block text-xs text-mist-400">
            {{
              t(
                "Un enlace a la web de otro de tus servicios (por ejemplo, a Jira desde Slack) se abre en ese servicio en vez de en el navegador.",
              )
            }}
          </span>
        </span>
      </label>

      <label class="flex items-start gap-3">
        <input v-model="launchAtLogin" type="checkbox" data-field="autostart" class="mt-1 size-4 accent-sea-deep" />
        <span>
          <span class="block text-sm font-medium text-navy-800">{{ t("Abrir Portelo al iniciar sesión") }}</span>
          <span class="block text-xs text-mist-400">{{ t("Arranca en la bandeja del sistema, si el escritorio la muestra.") }}</span>
        </span>
      </label>

      <div class="space-y-2" data-updates>
        <label class="flex items-start gap-3" :class="{ 'opacity-60': !updates.supported }">
          <input
            v-model="checkUpdates"
            type="checkbox"
            data-field="check-updates"
            class="mt-1 size-4 accent-sea-deep"
            :disabled="!updates.supported"
          />
          <span>
            <span class="block text-sm font-medium text-navy-800">{{ t("Buscar actualizaciones automáticamente") }}</span>
            <span class="block text-xs text-mist-400">
              {{
                updates.supported
                  ? t("Una vez al día. Las actualizaciones van firmadas y se instalan cuando tú lo decides.")
                  : t("Esta copia de Portelo se actualiza con su gestor de paquetes (o es una versión de desarrollo).")
              }}
            </span>
          </span>
        </label>
        <div class="flex items-center justify-between gap-3 pl-7 text-xs text-navy-700">
          <span>{{ t("Versión {version}", { version: updates.currentVersion }) }}</span>
          <button
            v-if="updates.supported"
            type="button"
            class="shrink-0 rounded-lg px-2.5 py-1 font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100 disabled:opacity-60"
            :disabled="checking"
            @click="checkNow"
          >
            {{ t("Buscar ahora") }}
          </button>
        </div>
        <p v-if="updateCheck" class="pl-7 text-xs text-navy-700" role="status" data-update-check>{{ updateCheck }}</p>
      </div>

      <div class="space-y-2" data-backup>
        <div class="flex items-center justify-between gap-3">
          <span>
            <span class="block text-sm font-medium text-navy-800">{{ t("Copia de la configuración") }}</span>
            <span class="block text-xs text-mist-400">
              {{ t("Espacios, servicios, sus opciones y estos ajustes, para llevarlos a otro equipo. No incluye las sesiones.") }}
            </span>
          </span>
          <span class="flex shrink-0 gap-2">
            <button
              type="button"
              class="rounded-lg px-2.5 py-1 text-xs font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100 disabled:opacity-60"
              data-action="export-config"
              :disabled="backupBusy"
              @click="exportConfig"
            >
              {{ t("Exportar") }}
            </button>
            <button
              type="button"
              class="rounded-lg px-2.5 py-1 text-xs font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100 disabled:opacity-60"
              data-action="import-config"
              :disabled="backupBusy"
              @click="importInput?.click()"
            >
              {{ t("Importar…") }}
            </button>
          </span>
          <input ref="importInput" type="file" accept=".json,application/json" class="hidden" data-field="import-file" @change="pickImport" />
        </div>
        <div v-if="pendingImport" class="space-y-2 rounded-xl px-3 py-2.5 text-sm text-navy-800 ring-1 ring-mist-200" data-import-preview>
          <ul class="space-y-0.5">
            <li>{{ t("Servicios que se añaden: {n}", { n: pendingImport.summary.services }) }}</li>
            <li>{{ t("Espacios nuevos: {n}", { n: pendingImport.summary.workspaces }) }}</li>
            <li v-if="pendingImport.summary.skipped > 0">
              {{ t("Servicios que ya tienes (no se repiten): {n}", { n: pendingImport.summary.skipped }) }}
            </li>
          </ul>
          <div v-if="pendingImport.summary.sensitive.length > 0" class="space-y-1.5 rounded-lg bg-clay/10 px-2.5 py-2 text-xs" data-import-sensitive>
            <p class="font-medium text-clay">
              {{ t("El fichero rebaja estas protecciones. Si no lo has creado tú, no las conserves:") }}
            </p>
            <ul class="list-disc space-y-0.5 break-all pl-4 text-navy-800">
              <li v-for="(option, index) in pendingImport.summary.sensitive" :key="index">{{ describeSensitive(option) }}</li>
            </ul>
            <label class="flex items-center gap-2">
              <input v-model="keepSensitive" type="checkbox" data-field="import-sensitive" class="size-4 accent-sea-deep" />
              {{ t("Conservarlas (si no, esos servicios preguntarán, usarán el proxy del sistema y no confiarán en esos certificados)") }}
            </label>
          </div>
          <label v-if="pendingImport.summary.settings" class="flex items-center gap-2 text-xs">
            <input v-model="importSettings" type="checkbox" data-field="import-settings" class="size-4 accent-sea-deep" />
            {{ t("Aplicar también sus ajustes (apariencia, idioma, vistas ocultas y enlaces)") }}
          </label>
          <div class="flex justify-end gap-2">
            <button type="button" class="rounded-lg px-2.5 py-1 text-xs text-navy-700 hover:bg-mist-100" @click="pendingImport = null">
              {{ t("Cancelar") }}
            </button>
            <button
              type="button"
              class="rounded-lg bg-sea-deep px-2.5 py-1 text-xs font-semibold text-white hover:bg-sea-deeper disabled:opacity-60"
              data-action="confirm-import"
              :disabled="backupBusy"
              @click="confirmImport"
            >
              {{ t("Importar") }}
            </button>
          </div>
        </div>
        <p v-if="backupMessage" class="break-all text-xs" :class="backupMessage.failed ? 'text-clay' : 'text-navy-700'" role="status" data-backup-message>
          {{ backupMessage.text }}
        </p>
      </div>

      <div class="rounded-xl bg-mist-100 px-3 py-2.5 text-sm text-navy-800" data-memory>
        <div class="flex items-center justify-between gap-3">
          <span>
            <template v-if="memory">{{ t("Portelo usa unos") }} <strong>{{ formatBytes(memory.totalBytes) }}</strong></template>
            <template v-else>{{ t("Uso de memoria no disponible") }}</template>
            · {{ loadedViews === 1 ? t("1 vista cargada") : t("{n} vistas cargadas", { n: loadedViews }) }}
          </span>
          <button
            type="button"
            class="shrink-0 rounded-lg px-2.5 py-1 text-xs font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-surface"
            @click="unloadNow"
          >
            {{ t("Descargar ahora") }}
          </button>
        </div>
        <p v-if="unloadedNow !== null" class="mt-1 text-xs text-navy-700" role="status">
          {{
            unloadedNow === 0
              ? t("No había vistas ocultas que descargar.")
              : unloadedNow === 1
                ? t("Se descargó 1 vista.")
                : t("Se descargaron {n} vistas.", { n: unloadedNow })
          }}
        </p>
        <p class="mt-1 text-xs text-mist-400">{{ t("Total de Portelo y de su motor web: no se puede medir cada servicio por separado.") }}</p>
      </div>

      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <!-- Stays in view while a long form scrolls. -->
      <div class="sticky -bottom-6 -mx-6 -mb-6 flex justify-end gap-2 bg-surface px-6 pb-6 pt-3">
        <button type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">{{ t("Cancelar") }}</button>
        <button type="submit" class="primary rounded-lg bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="busy">
          {{ t("Guardar") }}
        </button>
      </div>
    </form>
  </ModalDialog>
</template>
