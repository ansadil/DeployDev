<script setup lang="ts">
/**
 * @file Modal form for launching a detached container with `docker run -d`.
 *
 * Collects image, name, port mappings, environment variables, volume mounts,
 * restart policy, network and command override, converts newline-separated
 * textareas into clean arrays and submits them to the backend.
 *
 * @module components/RunContainerModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the run container unsaved-guard label follow the active language
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized run container modal strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added unsaved-changes guard and save-or-stay prompt on modal close with save success reporting
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created run container modal with ports, env, volumes, network and command fields
 */
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiPlayCircleOutline, mdiRocket } from '@mdi/js'
import * as api from '@/lib/api'
import { lines } from '@/lib/format'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'

const props = defineProps<{ open: boolean; hostId: string }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'created'): void }>()

const ui = useUiStore()
const guards = useUnsavedGuardStore()
const { t } = useI18n()

/** Form state for the new container. */
const form = reactive({
  image: '',
  name: '',
  ports: '',
  env: '',
  volumes: '',
  restartPolicy: 'unless-stopped',
  network: '',
  command: '',
})
/** Whether the run request is in flight. */
const running = ref(false)
/** Serialized form snapshot captured when the modal opened. */
const baseline = ref('')

/**
 * Captures the current form state for dirty comparison.
 *
 * @returns {string} Serialized form fields.
 */
function snapshot(): string {
  return JSON.stringify({ ...form })
}

/** True when the open form differs from its initial state. */
const dirty = computed(() => props.open && snapshot() !== baseline.value)

/**
 * Closes the modal, prompting to save or stay when the form has unsaved input.
 *
 * @returns {Promise<void>} Resolves after the modal closes or the prompt is cancelled.
 */
async function requestClose(): Promise<void> {
  if (running.value) return
  if (!dirty.value) {
    emit('close')
    return
  }
  const ok = await guards.confirmLeave([guardId])
  if (ok) emit('close')
}

watch(
  () => props.open,
  (open) => {
    if (!open) return
    form.image = ''
    form.name = ''
    form.ports = ''
    form.env = ''
    form.volumes = ''
    form.restartPolicy = 'unless-stopped'
    form.network = ''
    form.command = ''
    running.value = false
    baseline.value = snapshot()
  },
  { immediate: true },
)

/**
 * Validates and submits the container run request.
 *
 * @returns {Promise<boolean>} True when the container was created, false on failure or validation error.
 */
async function submit(): Promise<boolean> {
  if (running.value) return false
  if (!form.image.trim()) {
    ui.toast(t('hosts.runContainer.errors.imageRequired'), 'error')
    return false
  }
  running.value = true
  try {
    const id = await api.runContainer(props.hostId, {
      image: form.image.trim(),
      name: form.name.trim() || undefined,
      ports: lines(form.ports),
      env: lines(form.env),
      volumes: lines(form.volumes),
      restartPolicy: form.restartPolicy || undefined,
      network: form.network.trim() || undefined,
      command: form.command.trim() || undefined,
    })
    ui.toast(t('hosts.runContainer.started', { id: id.slice(0, 12) }), 'success')
    emit('created')
    emit('close')
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    running.value = false
  }
}

/** Guard id used when closing this modal so only its draft is checked. */
const guardId = useUnsavedGuard({
  label: () => t('hosts.runContainer.guardLabel'),
  isDirty: () => dirty.value,
  save: () => submit(),
})
</script>

<template>
  <BaseModal
    :open="open"
    :title="t('hosts.runContainer.title')"
    :subtitle="t('hosts.runContainer.subtitle')"
    :icon="mdiRocket"
    width="max-w-2xl"
    :dismissible="!running"
    @close="requestClose"
  >
    <form class="grid grid-cols-1 gap-4 sm:grid-cols-2" @submit.prevent="submit">
      <div class="sm:col-span-2">
        <label class="label">{{ t('hosts.runContainer.fields.image') }}</label>
        <input v-model="form.image" class="input mono" dir="ltr" placeholder="nginx:alpine" autofocus />
        <p class="field-hint">{{ t('hosts.runContainer.hints.image') }}</p>
      </div>
      <div>
        <label class="label">
          {{ t('hosts.runContainer.fields.name') }}
          <span class="normal-case tracking-normal text-slate-500">{{ t('hosts.common.optional') }}</span>
        </label>
        <input v-model="form.name" class="input mono" dir="ltr" placeholder="my-web" />
      </div>
      <div>
        <label class="label">{{ t('hosts.runContainer.fields.restartPolicy') }}</label>
        <select v-model="form.restartPolicy" class="select">
          <option value="">{{ t('hosts.runContainer.restartDefault') }}</option>
          <option value="no">no</option>
          <option value="on-failure">on-failure</option>
          <option value="always">always</option>
          <option value="unless-stopped">unless-stopped</option>
        </select>
      </div>
      <div>
        <label class="label">{{ t('hosts.runContainer.fields.ports') }}</label>
        <textarea
          v-model="form.ports"
          class="textarea mono h-24"
          dir="ltr"
          spellcheck="false"
          placeholder="8080:80&#10;127.0.0.1:5432:5432"
        />
        <p class="field-hint">{{ t('hosts.runContainer.hints.ports') }}</p>
      </div>
      <div>
        <label class="label">{{ t('hosts.runContainer.fields.env') }}</label>
        <textarea
          v-model="form.env"
          class="textarea mono h-24"
          dir="ltr"
          spellcheck="false"
          placeholder="TZ=UTC&#10;APP_ENV=production"
        />
        <p class="field-hint">{{ t('hosts.runContainer.hints.env') }}</p>
      </div>
      <div>
        <label class="label">{{ t('hosts.runContainer.fields.volumes') }}</label>
        <textarea
          v-model="form.volumes"
          class="textarea mono h-24"
          dir="ltr"
          spellcheck="false"
          placeholder="my-data:/var/lib/data&#10;/host/path:/container/path:ro"
        />
        <p class="field-hint">{{ t('hosts.runContainer.hints.volumes') }}</p>
      </div>
      <div>
        <label class="label">
          {{ t('hosts.runContainer.fields.network') }}
          <span class="normal-case tracking-normal text-slate-500">{{ t('hosts.common.optional') }}</span>
        </label>
        <input
          v-model="form.network"
          class="input mono"
          :placeholder="t('hosts.runContainer.placeholders.network')"
        />
        <label class="label mt-3">
          {{ t('hosts.runContainer.fields.command') }}
          <span class="normal-case tracking-normal text-slate-500">{{ t('hosts.common.optional') }}</span>
        </label>
        <input
          v-model="form.command"
          class="input mono"
          :placeholder="t('hosts.runContainer.placeholders.command')"
        />
      </div>
      <button type="submit" class="hidden" />
    </form>

    <template #footer>
      <button class="btn" type="button" :disabled="running" @click="requestClose">
        {{ t('common.actions.cancel') }}
      </button>
      <button class="btn btn-primary" type="button" :disabled="running" @click="submit">
        <MdiIcon :path="mdiPlayCircleOutline" :size="17" />
        {{ running ? t('hosts.runContainer.starting') : t('hosts.runContainer.submit') }}
      </button>
    </template>
  </BaseModal>
</template>
