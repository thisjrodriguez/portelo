<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { api, isCommandError } from "../lib/api";
import { CATEGORIES, catalogEntry, searchCatalog, siteUrl, type CatalogEntry } from "../lib/catalog";
import { ACCEPTED_IMAGES, MAX_IMAGE_BYTES, readAsDataUrl } from "../lib/imageFile";
import { t } from "../lib/i18n";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { MediaPermission, Service } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ModalDialog from "./ModalDialog.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const props = defineProps<{ service?: Service | null }>();
const emit = defineEmits<{ close: [] }>();

const editing = computed(() => !!props.service);

// Adding starts by picking from the catalog; editing goes straight to the form.
const step = ref<"pick" | "form">(editing.value ? "form" : "pick");
/** Chosen catalog entry; null means "other service" (free URL). */
const entry = ref<CatalogEntry | null>(catalogEntry(props.service?.catalogId) ?? null);
/** A fixed-URL entry whose address the user chose to change. */
const customUrl = ref(false);
const query = ref("");

const name = ref(props.service?.name ?? "");
const url = ref(props.service?.url ?? "");
const site = ref("");
const workspaceId = ref(props.service?.workspaceId ?? store.selectedWorkspaceId.value ?? "");
const nameError = ref<string | null>(null);
const urlError = ref<string | null>(null);
const formError = ref<string | null>(null);
const normalizedUrl = ref<string | null>(null);
const busy = ref(false);
const form = ref<HTMLFormElement | null>(null);

// Typing again clears a stale address error.
watch([url, site], () => (urlError.value = null));

/** Icon change applied on save (editing only): a new file, removal, or nothing. */
const iconFile = ref<File | null>(null);
const iconPreview = ref<string | null>(null);
const removeIcon = ref(false);
const iconError = ref<string | null>(null);
const iconInput = ref<HTMLInputElement | null>(null);
const currentIcon = computed(() => (props.service ? store.state.customIcons[props.service.id] : undefined));
/** What the avatar preview shows: the new icon, none (removed), or the stored one. */
const shownIcon = computed(() => iconPreview.value ?? (removeIcon.value ? null : (currentIcon.value ?? null)));

async function pickIcon(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  iconError.value = null;
  if (file.size > MAX_IMAGE_BYTES) {
    iconError.value = errorMessage({ code: "logo_too_large", message: "" });
    return;
  }
  try {
    iconPreview.value = await readAsDataUrl(file);
    iconFile.value = file;
    removeIcon.value = false;
  } catch {
    iconError.value = errorMessage({ code: "logo_encoding", message: "" });
  }
}

function clearIcon() {
  iconFile.value = null;
  iconPreview.value = null;
  removeIcon.value = true;
}

/** Proxy and user agent (editing only); empty means the defaults. */
const proxy = ref(props.service?.proxy ?? "");
const userAgent = ref(props.service?.userAgent ?? "");
const proxyError = ref<string | null>(null);
const userAgentError = ref<string | null>(null);
const networkOpen = ref(!!(props.service?.proxy || props.service?.userAgent || props.service?.trustedCertificates?.length));
const trustedCertificates = computed(
  () => store.state.config?.services.find((s) => s.id === props.service?.id)?.trustedCertificates ?? [],
);
/** A current desktop browser, for services that turn away unknown ones. */
const CHROME_USER_AGENT =
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
watch(proxy, () => (proxyError.value = null));
watch(userAgent, () => (userAgentError.value = null));

/** Microphone and camera answer, only editable for an existing service. */
const mediaPermission = ref<MediaPermission>(props.service?.mediaPermission ?? "ask");
const moving = computed(() => !!props.service && props.service.workspaceId !== workspaceId.value);
const results = computed(() => searchCatalog(query.value));
const groups = computed(() =>
  CATEGORIES.map((category) => ({ category, entries: results.value.filter((e) => e.category === category) })).filter(
    (g) => g.entries.length > 0,
  ),
);

/** What the form asks for, depending on the chosen entry. */
const urlMode = computed<"fixed" | "site" | "free">(() => {
  if (editing.value || !entry.value || customUrl.value) return "free";
  if (entry.value.url) return "fixed";
  if (entry.value.site) return "site";
  return "free";
});
const effectiveUrl = computed(() => {
  if (urlMode.value === "fixed") return entry.value?.url ?? "";
  if (urlMode.value === "site" && entry.value) return site.value.trim() ? siteUrl(entry.value, site.value) : "";
  return url.value;
});
const urlPlaceholder = computed(
  () => (entry.value?.selfHosted ? t(entry.value.selfHosted.placeholder) : t("https://app.ejemplo.com o http://grafana.lan:3000")),
);

/** "Slack", or "Slack 2" if this workspace already has a "Slack" (second account). */
function suggestedName(base: string): string {
  const taken = new Set(store.servicesOf(workspaceId.value).map((s) => s.name.toLowerCase()));
  if (!taken.has(base.toLowerCase())) return base;
  let n = 2;
  while (taken.has(`${base} ${n}`.toLowerCase())) n += 1;
  return `${base} ${n}`;
}

async function choose(chosen: CatalogEntry | null) {
  entry.value = chosen;
  customUrl.value = false;
  name.value = chosen ? suggestedName(chosen.name) : "";
  url.value = "";
  site.value = "";
  nameError.value = urlError.value = formError.value = normalizedUrl.value = null;
  step.value = "form";
  await nextTick();
  // Focus the first thing the user has to type.
  const order = chosen?.url ? ["name"] : ["site", "url", "name"];
  const field = order
    .map((f) => form.value?.querySelector<HTMLInputElement>(`[data-field=${f}]`))
    .find((el) => el);
  field?.focus();
}

function pickFirst() {
  const first = results.value[0];
  if (first) void choose(first);
}

async function checkUrl() {
  urlError.value = null;
  normalizedUrl.value = null;
  if (!url.value.trim()) return;
  try {
    const normalized = await api.validateServiceUrl(url.value);
    if (normalized !== url.value.trim()) normalizedUrl.value = normalized;
  } catch (e) {
    urlError.value = errorMessage(e);
  }
}

async function submit() {
  nameError.value = urlError.value = formError.value = proxyError.value = userAgentError.value = null;
  if (urlMode.value === "site" && !site.value.trim()) {
    urlError.value = t("Escribe el nombre del sitio ({example}).", { example: t(entry.value?.site?.placeholder ?? "") });
    return;
  }
  busy.value = true;
  const input = {
    name: name.value,
    url: effectiveUrl.value,
    workspaceId: workspaceId.value,
    catalogId: entry.value?.id ?? null,
  };
  try {
    if (props.service) {
      // First, so an invalid proxy stops the save before anything changes.
      if (proxy.value.trim() !== (props.service.proxy ?? "") || userAgent.value.trim() !== (props.service.userAgent ?? "")) {
        await store.setNetwork(props.service.id, proxy.value, userAgent.value);
      }
      await store.updateService(props.service.id, input);
      if (mediaPermission.value !== (props.service.mediaPermission ?? "ask")) {
        await store.setMediaPermission(props.service.id, mediaPermission.value);
      }
      if (iconFile.value) await store.setServiceIcon(props.service.id, iconFile.value);
      else if (removeIcon.value && currentIcon.value) await store.removeServiceIcon(props.service.id);
    } else await store.addService(input);
    emit("close");
  } catch (e) {
    const code = isCommandError(e) ? e.code : "";
    if (code.startsWith("url_")) urlError.value = errorMessage(e);
    else if (code.startsWith("name_")) nameError.value = errorMessage(e);
    else if (code === "proxy_invalid") {
      proxyError.value = errorMessage(e);
      networkOpen.value = true;
    } else if (code === "user_agent_invalid") {
      userAgentError.value = errorMessage(e);
      networkOpen.value = true;
    }
    else formError.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog
    :title="
      editing
        ? t('Editar servicio')
        : step === 'pick'
          ? t('Añadir servicio')
          : entry
            ? t('Añadir {name}', { name: entry.name })
            : t('Añadir otro servicio')
    "
    :size="step === 'pick' ? 'xl' : 'lg'"
    @close="emit('close')"
  >
    <!-- Step 1: pick a service from the catalog -->
    <div v-if="step === 'pick'" class="space-y-4">
      <input
        v-model="query"
        type="search"
        :placeholder="t('Buscar: Slack, correo, Grafana…')"
        :aria-label="t('Buscar servicio')"
        class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        @keydown.enter.prevent="pickFirst"
      />
      <div class="max-h-[55vh] space-y-4 overflow-y-auto pr-1">
        <section v-for="group in groups" :key="group.category">
          <h3 class="mb-2 text-xs font-semibold text-mist-400">{{ t(group.category) }}</h3>
          <div class="grid grid-cols-3 gap-2">
            <button
              v-for="item in group.entries"
              :key="item.id"
              class="flex items-center gap-2.5 rounded-xl border border-mist-200 bg-surface px-2.5 py-2 text-left text-sm text-navy-900 hover:border-sea hover:bg-sea-foam/60"
              @click="choose(item)"
            >
              <ServiceAvatar :id="item.id" :name="item.name" :catalog-id="item.id" size="sm" />
              <span class="min-w-0 flex-1 truncate">{{ item.name }}</span>
            </button>
          </div>
        </section>
        <p v-if="groups.length === 0" class="py-4 text-center text-sm text-navy-700">
          {{ t("«{query}» no está en la lista. Puedes añadirlo con su dirección.", { query }) }}
        </p>
      </div>
      <button
        class="flex w-full items-center gap-3 rounded-xl border border-dashed border-navy-300 px-3 py-2.5 text-left text-sm text-navy-800 hover:border-sea hover:bg-sea-foam/60"
        @click="choose(null)"
      >
        <span class="flex size-7 items-center justify-center rounded-lg bg-mist-100 text-navy-700"><AppIcon name="plus" :size="16" /></span>
        <span>
          <span class="block font-medium">{{ t("Otro servicio") }}</span>
          <span class="block text-xs text-mist-400">{{ t("Escribe la dirección de cualquier web o panel interno") }}</span>
        </span>
      </button>
    </div>

    <!-- Step 2 (or editing): service details -->
    <form v-else ref="form" class="space-y-4" @submit.prevent="submit">
      <button
        v-if="!editing"
        type="button"
        class="-mt-1 flex items-center gap-1 text-xs text-navy-600 hover:text-navy-900"
        @click="step = 'pick'"
      >
        <AppIcon name="up" :size="14" class="-rotate-90" /> {{ t("Elegir otro servicio") }}
      </button>

      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Nombre") }}</span>
        <input
          v-model="name"
          data-field="name"
          maxlength="60"
          :placeholder="t('Slack del trabajo, Telegram personal…')"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        />
        <span v-if="nameError" class="mt-1 block text-sm text-clay" role="alert">{{ nameError }}</span>
        <span v-else-if="!editing" class="mt-1 block text-xs text-mist-400">
          {{ t("Para usar otra cuenta del mismo servicio, añádelo otra vez con un nombre distinto.") }}
        </span>
      </label>

      <!-- Fixed address from the catalog -->
      <div v-if="urlMode === 'fixed'" class="rounded-xl bg-mist-100 px-3 py-2">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-navy-700">{{ t("Dirección") }}</span>
          <button type="button" class="text-xs text-navy-600 underline-offset-2 hover:underline" @click="(customUrl = true), (url = entry?.url ?? '')">
            {{ t("Usar otra dirección") }}
          </button>
        </div>
        <div class="truncate font-mono text-[12px] text-navy-900">{{ entry?.url }}</div>
      </div>

      <!-- Address built from a site name -->
      <label v-else-if="urlMode === 'site'" class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t(entry?.site?.label ?? "") }}</span>
        <input
          v-model="site"
          data-field="site"
          spellcheck="false"
          :placeholder="t(entry?.site?.placeholder ?? '')"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 font-mono text-[13px] outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        />
        <span v-if="urlError" class="mt-1 block text-sm text-clay" role="alert">{{ urlError }}</span>
        <span v-else class="mt-1 block truncate text-xs text-navy-600">
          {{ effectiveUrl ? t("Se abrirá {url}", { url: effectiveUrl }) : t("Por ejemplo: {example}", { example: t(entry?.site?.placeholder ?? "") }) }}
        </span>
      </label>

      <!-- Free address: self-hosted, other service, or editing -->
      <label v-else class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Dirección") }}</span>
        <input
          v-model="url"
          data-field="url"
          inputmode="url"
          spellcheck="false"
          :placeholder="urlPlaceholder"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 font-mono text-[13px] outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
          @blur="checkUrl"
        />
        <span v-if="urlError" class="mt-1 block text-sm text-clay" role="alert">{{ urlError }}</span>
        <span v-else-if="normalizedUrl" class="mt-1 block text-xs text-navy-600">{{ t("Se guardará como {url}", { url: normalizedUrl }) }}</span>
        <span v-else-if="entry?.selfHosted" class="mt-1 block text-xs text-mist-400">
          {{ t("La dirección de tu instalación de {name}. Se admiten http:// y https://.", { name: entry.name }) }}
        </span>
        <span v-else class="mt-1 block text-xs text-mist-400">{{ t("Se admiten http:// y https://, también paneles de tu red interna.") }}</span>
      </label>

      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Espacio de trabajo") }}</span>
        <select
          v-model="workspaceId"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        >
          <option v-for="ws in store.workspaces.value" :key="ws.id" :value="ws.id">{{ ws.name }}</option>
        </select>
      </label>

      <div v-if="editing && service">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Icono") }} <span class="font-normal text-mist-400">{{ t("(opcional)") }}</span></span>
        <div class="flex items-center gap-3">
          <ServiceAvatar :id="service.id" :name="name || service.name" :catalog-id="service.catalogId" :custom="shownIcon" size="lg" />
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                data-field="icon"
                class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100"
                @click="iconInput?.click()"
              >
                <AppIcon name="image" :size="16" /> {{ shownIcon ? t("Cambiar imagen…") : t("Elegir imagen…") }}
              </button>
              <button v-if="shownIcon" type="button" class="rounded-lg px-3 py-1.5 text-sm text-clay hover:bg-clay/5" @click="clearIcon">
                {{ t("Usar el de la web") }}
              </button>
            </div>
            <p class="mt-1.5 text-xs text-mist-400">{{ t("Sustituye al icono de la web. PNG, SVG, JPEG, WebP, GIF o ICO de hasta 512 KB.") }}</p>
            <p v-if="iconError" class="mt-1 text-sm text-clay" role="alert">{{ iconError }}</p>
          </div>
          <input ref="iconInput" type="file" :accept="ACCEPTED_IMAGES" class="hidden" data-field="icon-file" @change="pickIcon" />
        </div>
      </div>

      <label v-if="editing" class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Micrófono y cámara") }}</span>
        <select
          v-model="mediaPermission"
          data-field="media"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        >
          <option value="ask">{{ t("Preguntar cada vez") }}</option>
          <option value="allow">{{ t("Permitir siempre") }}</option>
          <option value="deny">{{ t("Denegar siempre") }}</option>
        </select>
        <span v-if="service?.mediaOrigin && mediaPermission === (service.mediaPermission ?? 'ask')" class="mt-1 block text-xs text-mist-400">
          {{ t("La respuesta guardada se aplica a {origin}. Si la cambias, se aplicará a la dirección del servicio.", { origin: service.mediaOrigin }) }}
        </span>
        <span class="mt-1 block text-xs text-mist-400">
          {{ t("Solo para la propia web del servicio: cualquier otra web que se abra en él vuelve a preguntar. Compartir la pantalla no está disponible.") }}
        </span>
      </label>

      <details v-if="editing && service" :open="networkOpen" class="rounded-xl border border-mist-200 px-3 py-2" @toggle="networkOpen = ($event.target as HTMLDetailsElement).open">
        <summary class="cursor-pointer text-sm font-medium text-navy-800" data-field="network">{{ t("Red avanzada") }}</summary>
        <div class="mt-3 space-y-4 pb-1">
          <label class="block">
            <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Proxy") }}</span>
            <input
              v-model="proxy"
              data-field="proxy"
              spellcheck="false"
              :placeholder="t('El del sistema')"
              class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 font-mono text-[13px] outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
            />
            <span v-if="proxyError" class="mt-1 block text-sm text-clay" role="alert">{{ proxyError }}</span>
            <span v-else class="mt-1 block text-xs text-mist-400">
              {{ t("Por ejemplo http://proxy.lan:3128 o socks5://127.0.0.1:1080. Las direcciones de este equipo no pasan por él.") }}
            </span>
          </label>
          <label class="block">
            <span class="mb-1.5 flex items-center justify-between gap-2 text-sm font-medium text-navy-800">
              {{ t("User agent") }}
              <button type="button" class="text-xs font-normal text-navy-600 underline-offset-2 hover:underline" @click="userAgent = CHROME_USER_AGENT">
                {{ t("Usar uno de Chrome") }}
              </button>
            </span>
            <input
              v-model="userAgent"
              data-field="user-agent"
              spellcheck="false"
              :placeholder="t('El del motor web')"
              class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 font-mono text-[12px] outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
            />
            <span v-if="userAgentError" class="mt-1 block text-sm text-clay" role="alert">{{ userAgentError }}</span>
            <span v-else class="mt-1 block text-xs text-mist-400">
              {{ t("Para servicios que no admiten este navegador. Cambiarlo puede hacer que la web funcione peor.") }}
            </span>
          </label>
          <div v-if="trustedCertificates.length" data-trusted-certificates>
            <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Certificados de confianza") }}</span>
            <ul class="space-y-1.5">
              <li v-for="cert in trustedCertificates" :key="cert.host" class="flex items-start gap-2 rounded-lg bg-mist-100 px-3 py-2 text-xs">
                <span class="min-w-0 flex-1">
                  <span class="block font-medium text-navy-900">{{ cert.host }}</span>
                  <span class="block break-all font-mono text-[11px] text-navy-600">{{ cert.fingerprint }}</span>
                </span>
                <button type="button" class="shrink-0 rounded-md px-2 py-1 text-clay hover:bg-clay/5" @click="store.removeTrustedCertificate(service.id, cert.host)">
                  {{ t("Quitar") }}
                </button>
              </li>
            </ul>
            <span class="mt-1 block text-xs text-mist-400">{{ t("Al quitar uno, deja de aceptarse cuando reinicies Portelo.") }}</span>
          </div>
        </div>
      </details>

      <p v-if="moving" class="rounded-xl bg-mist-100 px-3 py-2 text-xs leading-relaxed text-navy-700">
        {{ t("Al moverlo de espacio conserva su sesión: el perfil de navegación no cambia.") }}
      </p>
      <p v-if="formError" class="text-sm text-clay" role="alert">{{ formError }}</p>
      <!-- Stays in view while a long form scrolls. -->
      <div class="sticky -bottom-6 -mx-6 -mb-6 flex justify-end gap-2 bg-surface px-6 pb-6 pt-3">
        <button type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">{{ t("Cancelar") }}</button>
        <button type="submit" class="primary rounded-lg bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="busy">
          {{ editing ? t("Guardar cambios") : t("Añadir y abrir") }}
        </button>
      </div>
    </form>
  </ModalDialog>
</template>
