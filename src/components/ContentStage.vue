<script setup lang="ts">
import { localeTag, t } from "../lib/i18n";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { CERTIFICATE_PROBLEMS, loadFailureHint, loadFailureTitle } from "../lib/messages";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const emit = defineEmits<{ add: [] }>();
const stage = ref<HTMLElement | null>(null);
const emptyWorkspace = computed(() => store.workspaceServices.value.length === 0);
const service = store.activeService;
const status = computed(() => (service.value ? (store.state.views[service.value.id] ?? null) : null));
const failure = computed(() => (status.value?.state === "failed" ? status.value : null));
const certificate = computed(() => failure.value?.certificate ?? null);
const trustable = computed(() => !!certificate.value && !certificate.value.problems.includes("revoked"));

function formatDate(iso: string) {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? iso : date.toLocaleDateString(localeTag(), { dateStyle: "long" });
}

let observer: ResizeObserver | null = null;
let frame = 0;
let measured = false;

/** Reports the stage rectangle so Rust can place the service webview over it. */
function measure() {
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(async () => {
    if (!stage.value) return;
    const r = stage.value.getBoundingClientRect();
    await store.setBounds({ x: r.left, y: r.top, width: r.width, height: r.height });
    if (!measured) {
      measured = true;
      await store.openInitialService();
    }
  });
}

onMounted(() => {
  observer = new ResizeObserver(measure);
  if (stage.value) observer.observe(stage.value);
  window.addEventListener("resize", measure);
  measure();
});

onBeforeUnmount(() => {
  observer?.disconnect();
  window.removeEventListener("resize", measure);
});
</script>

<template>
  <!-- The service webview is placed exactly over this element; what is drawn
       here is only visible while no webview covers it. -->
  <section ref="stage" class="relative flex flex-1 items-center justify-center overflow-hidden bg-mist-100">
    <div v-if="emptyWorkspace" class="max-w-sm text-center">
      <div class="mx-auto mb-5 flex justify-center">
        <BrandMark :size="56" />
      </div>
      <h2 class="text-2xl font-semibold tracking-tight text-navy-900">{{ t("Este espacio está vacío") }}</h2>
      <p class="mt-2 text-sm leading-relaxed text-slate">
        {{ t("Añade la dirección de un servicio web —Slack, Telegram, Grafana o un panel interno— para tenerlo a mano en esta ventana.") }}
      </p>
      <button class="mt-5 rounded-lg bg-sea-deep px-4 py-2.5 text-sm font-semibold text-white hover:bg-sea-deeper" @click="emit('add')">
        {{ t("Añadir servicio") }}
      </button>
    </div>

    <div v-else-if="!service" class="text-center text-sm text-slate">
      {{ t("Elige un servicio en la barra lateral.") }}
    </div>

    <div v-else-if="service.disabled" class="max-w-sm text-center">
      <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" size="lg" class="mx-auto opacity-60" />
      <h2 class="mt-4 text-lg font-semibold text-navy-900">{{ t("{name} está desactivado", { name: service.name }) }}</h2>
      <p class="mt-1 text-sm text-slate">{{ t("No se carga ni avisa de nada. Su sesión se conserva.") }}</p>
      <button class="mt-4 rounded-lg bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper" @click="store.setDisabled(service.id, false)">
        {{ t("Activar") }}
      </button>
    </div>

    <div v-else-if="failure" class="max-w-xl rounded-2xl bg-surface p-6 shadow-sm ring-1 ring-mist-200" role="alert">
      <div class="flex items-start gap-3">
        <span class="mt-0.5 text-clay"><AppIcon name="alert" :size="22" /></span>
        <div class="min-w-0">
          <h2 class="text-lg font-semibold text-navy-900">{{ loadFailureTitle(failure.code) }}</h2>
          <p class="mt-1 text-sm leading-relaxed text-slate">{{ loadFailureHint(failure.code, !!certificate) }}</p>
          <div v-if="certificate" class="mt-3 space-y-2 text-sm" data-certificate>
            <p v-if="certificate.changed" class="rounded-lg bg-clay/10 px-3 py-2 leading-relaxed text-clay" role="alert">
              {{
                t(
                  "El certificado de {host} ha cambiado desde que confiaste en él. Puede ser una renovación o alguien interceptando la conexión: compruébalo antes de aceptarlo.",
                  { host: certificate.host },
                )
              }}
            </p>
            <ul class="list-disc space-y-0.5 pl-5 text-navy-800">
              <li v-for="problem in certificate.problems" :key="problem">{{ t(CERTIFICATE_PROBLEMS[problem]) }}</li>
            </ul>
            <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 rounded-lg bg-mist-100 px-3 py-2 text-xs">
              <dt class="text-mist-400">{{ t("Servidor") }}</dt>
              <dd class="break-all text-navy-900">{{ certificate.host }}</dd>
              <template v-if="certificate.subject">
                <dt class="text-mist-400">{{ t("Emitido para") }}</dt>
                <dd class="break-all text-navy-900">{{ certificate.subject }}</dd>
              </template>
              <template v-if="certificate.issuer">
                <dt class="text-mist-400">{{ t("Emitido por") }}</dt>
                <dd class="break-all text-navy-900">{{ certificate.issuer }}</dd>
              </template>
              <template v-if="certificate.expires">
                <dt class="text-mist-400">{{ t("Válido hasta") }}</dt>
                <dd class="text-navy-900">{{ formatDate(certificate.expires) }}</dd>
              </template>
              <dt class="text-mist-400">{{ t("Huella SHA-256") }}</dt>
              <dd class="break-all font-mono text-[11px] text-navy-900" data-fingerprint>{{ certificate.fingerprint }}</dd>
            </dl>
          </div>
          <p class="mt-3 break-all rounded-lg bg-mist-100 px-2 py-1.5 font-mono text-[11px] text-navy-600">
            {{ failure.url }}<template v-if="!certificate"><br />{{ failure.detail }}</template>
          </p>
        </div>
      </div>
      <div class="mt-5 flex flex-wrap justify-end gap-2">
        <button
          v-if="certificate && trustable"
          class="mr-auto rounded-xl px-4 py-2 text-sm font-medium text-clay ring-1 ring-clay/40 hover:bg-clay/5"
          data-action="trust-certificate"
          @click="store.trustCertificate(service.id, certificate.host, certificate.fingerprint)"
        >
          {{ t("Confiar en este certificado") }}
        </button>
        <button class="rounded-xl px-4 py-2 text-sm text-slate hover:bg-mist-100" @click="store.openInBrowser(service.id)">
          {{ t("Abrir en el navegador") }}
        </button>
        <button class="rounded-lg bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper" @click="store.retry(service.id)">
          {{ t("Reintentar") }}
        </button>
      </div>
    </div>

    <div v-else-if="!status && store.state.opening !== service.id" class="max-w-sm text-center">
      <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" size="lg" class="mx-auto" />
      <h2 class="mt-4 text-lg font-semibold text-navy-900">{{ service.name }}</h2>
      <p class="mt-1 text-sm text-slate">{{ t("La vista está descargada. La sesión se conserva.") }}</p>
      <button class="mt-4 rounded-lg bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper" @click="store.selectService(service.id)">
        {{ t("Abrir") }}
      </button>
    </div>

    <div v-else class="flex flex-col items-center gap-3 text-sm text-slate">
      <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" size="lg" class="animate-pulse" />
      <span>{{ status?.state === "loaded" ? service.name : t("Cargando {name}…", { name: service.name }) }}</span>
    </div>
  </section>
</template>
