<script setup lang="ts">
/**
 * @file Modal form for creating and editing Docker host connections.
 *
 * Supports local engines and SSH hosts with password or private-key auth.
 * Secrets are never prefilled: on edit, stored credentials are reused unless a
 * new value is entered. A connection test probes SSH and Docker, captures the
 * verified host key fingerprint and offers to trust it on save.
 *
 * @module components/HostFormModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the host form unsaved-guard label follow the active language
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized host connection form strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added unsaved-changes guard and save-or-stay prompt on modal close with save success reporting
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created host connection form modal with SSH auth, key pinning and connection testing
 */
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiAlertCircle,
  mdiCheckCircle,
  mdiDocker,
  mdiKey,
  mdiLaptop,
  mdiLock,
  mdiServerNetwork,
  mdiWifi,
} from '@mdi/js'
import * as api from '@/lib/api'
import type { AuthType, Host, HostInput, HostKind, TestResult } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'

const props = withDefaults(defineProps<{ open: boolean; host?: Host | null }>(), { host: null })
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved', host: Host): void }>()

const ui = useUiStore()
const guards = useUnsavedGuardStore()
const { t } = useI18n()

/** Form state synchronized with the target host. */
const form = reactive({
  name: '',
  kind: 'local' as HostKind,
  dockerHost: '',
  sshHost: '',
  sshPort: 22,
  sshUser: '',
  authType: 'password' as AuthType,
  password: '',
  privateKey: '',
  passphrase: '',
  hostFingerprint: '',
})

/** Whether a connection test or save request is in flight. */
const testing = ref(false)
/** Whether a save request is in flight. */
const saving = ref(false)
/** Last connection test result. */
const testResult = ref<TestResult | null>(null)

/** Title reflecting create vs edit mode. */
const title = computed(() => (props.host ? t('hosts.hostForm.editTitle') : t('hosts.hostForm.addTitle')))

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
  if (saving.value || testing.value) return
  if (!dirty.value) {
    emit('close')
    return
  }
  const ok = await guards.confirmLeave([guardId])
  if (ok) emit('close')
}

/**
 * Resets the form from the host prop when the modal opens.
 *
 * @returns {void}
 */
function reset(): void {
  const h = props.host
  form.name = h?.name ?? ''
  form.kind = h?.kind ?? 'local'
  form.dockerHost = h?.dockerHost ?? ''
  form.sshHost = h?.sshHost ?? ''
  form.sshPort = h?.sshPort ?? 22
  form.sshUser = h?.sshUser ?? ''
  form.authType = h?.authType ?? 'password'
  form.password = ''
  form.privateKey = ''
  form.passphrase = ''
  form.hostFingerprint = h?.hostFingerprint ?? ''
  testResult.value = null
}

watch(
  () => [props.open, props.host?.id] as const,
  ([open]) => {
    if (!open) return
    reset()
    baseline.value = snapshot()
  },
  { immediate: true },
)

/**
 * Builds the backend payload from current form state.
 *
 * @returns {HostInput} Host input payload.
 */
function payload(): HostInput {
  const base: HostInput = {
    id: props.host?.id,
    name: form.name.trim(),
    kind: form.kind,
  }
  if (form.kind === 'local') {
    base.dockerHost = form.dockerHost.trim() || undefined
    return base
  }
  base.sshHost = form.sshHost.trim()
  base.sshPort = Number(form.sshPort) || 22
  base.sshUser = form.sshUser.trim()
  base.authType = form.authType
  base.hostFingerprint = form.hostFingerprint.trim() || undefined
  if (form.authType === 'password') {
    if (form.password) base.password = form.password
  } else {
    if (form.privateKey.trim()) base.privateKey = form.privateKey
    if (form.passphrase) base.passphrase = form.passphrase
  }
  return base
}

/**
 * Tests the current connection settings without saving.
 *
 * @returns {Promise<void>} Resolves when the test completes.
 */
async function runTest(): Promise<void> {
  if (testing.value) return
  testing.value = true
  testResult.value = null
  try {
    const result = await api.testHost(payload())
    testResult.value = result
    if (result.fingerprint) form.hostFingerprint = result.fingerprint
  } catch (e: unknown) {
    testResult.value = {
      ok: false,
      message: typeof e === 'string' ? e : e instanceof Error ? e.message : String(e),
    }
  } finally {
    testing.value = false
  }
}

/**
 * Validates and saves the host through the backend.
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function submit(): Promise<boolean> {
  if (saving.value) return false
  if (!form.name.trim()) {
    ui.toast(t('hosts.hostForm.errors.nameRequired'), 'error')
    return false
  }
  if (form.kind === 'ssh') {
    if (!form.sshHost.trim() || !form.sshUser.trim()) {
      ui.toast(t('hosts.hostForm.errors.sshRequired'), 'error')
      return false
    }
    if (form.authType === 'password' && !form.password && !props.host?.hasPassword) {
      ui.toast(t('hosts.hostForm.errors.passwordRequired'), 'error')
      return false
    }
    if (form.authType === 'key' && !form.privateKey.trim() && !props.host?.hasKey) {
      ui.toast(t('hosts.hostForm.errors.keyRequired'), 'error')
      return false
    }
  }
  saving.value = true
  try {
    const saved = await api.saveHost(payload())
    ui.toast(t('hosts.hostForm.saved', { name: saved.name }), 'success')
    emit('saved', saved)
    emit('close')
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

/** Guard id used when closing this modal so only its draft is checked. */
const guardId = useUnsavedGuard({
  label: () => t('hosts.hostForm.guardLabel'),
  isDirty: () => dirty.value,
  save: () => submit(),
})
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="host ? t('hosts.hostForm.subtitleEdit') : t('hosts.hostForm.subtitleCreate')"
    :icon="mdiServerNetwork"
    width="max-w-2xl"
    :dismissible="!saving && !testing"
    @close="requestClose"
  >
    <form class="space-y-4" @submit.prevent="submit">
      <div>
        <label class="label">{{ t('hosts.hostForm.fields.displayName') }}</label>
        <input v-model="form.name" class="input" :placeholder="t('hosts.hostForm.placeholders.name')" autofocus />
      </div>

      <div>
        <label class="label">{{ t('hosts.hostForm.fields.connectionType') }}</label>
        <div class="grid grid-cols-2 gap-2">
          <button
            class="glass-soft flex items-center gap-3 px-3.5 py-3 text-start transition"
            :class="form.kind === 'local' ? 'accent-ring' : 'hover:border-white/15'"
            type="button"
            @click="form.kind = 'local'"
          >
            <MdiIcon :path="mdiLaptop" :size="22" :class="form.kind === 'local' ? 'accent-text' : 'text-slate-400'" />
            <span>
              <span class="block text-sm font-bold text-white">{{ t('hosts.hostForm.kinds.localTitle') }}</span>
              <span class="block text-[11px] text-slate-400">{{ t('hosts.hostForm.kinds.localHint') }}</span>
            </span>
          </button>
          <button
            class="glass-soft flex items-center gap-3 px-3.5 py-3 text-start transition"
            :class="form.kind === 'ssh' ? 'accent-ring' : 'hover:border-white/15'"
            type="button"
            @click="form.kind = 'ssh'"
          >
            <MdiIcon :path="mdiDocker" :size="22" :class="form.kind === 'ssh' ? 'accent-text' : 'text-slate-400'" />
            <span>
              <span class="block text-sm font-bold text-white">{{ t('hosts.hostForm.kinds.sshTitle') }}</span>
              <span class="block text-[11px] text-slate-400">{{ t('hosts.hostForm.kinds.sshHint') }}</span>
            </span>
          </button>
        </div>
      </div>

      <div v-if="form.kind === 'local'">
        <label class="label">
          {{ t('hosts.hostForm.fields.dockerEndpoint') }}
          <span class="normal-case tracking-normal text-slate-500">{{ t('hosts.common.optional') }}</span>
        </label>
        <input
          v-model="form.dockerHost"
          class="input mono"
          dir="ltr"
          :placeholder="t('hosts.hostForm.placeholders.dockerEndpoint')"
        />
        <p class="field-hint">{{ t('hosts.hostForm.hints.dockerEndpoint') }}</p>
      </div>

      <template v-else>
        <div class="grid grid-cols-[1fr_110px] gap-3">
          <div>
            <label class="label">{{ t('hosts.hostForm.fields.sshHostname') }}</label>
            <input
              v-model="form.sshHost"
              class="input mono"
              dir="ltr"
              :placeholder="t('hosts.hostForm.placeholders.sshHostname')"
            />
          </div>
          <div>
            <label class="label">{{ t('hosts.hostForm.fields.port') }}</label>
            <input v-model.number="form.sshPort" class="input mono" type="number" min="1" max="65535" />
          </div>
        </div>
        <div>
          <label class="label">{{ t('hosts.hostForm.fields.sshUser') }}</label>
          <input
            v-model="form.sshUser"
            class="input mono"
            dir="ltr"
            :placeholder="t('hosts.hostForm.placeholders.sshUser')"
            autocomplete="off"
          />
        </div>

        <div>
          <label class="label">{{ t('hosts.hostForm.fields.authentication') }}</label>
          <div class="flex gap-2">
            <button
              class="chip"
              :class="{ 'chip-active': form.authType === 'password' }"
              type="button"
              @click="form.authType = 'password'"
            >
              <MdiIcon :path="mdiLock" :size="15" />
              {{ t('hosts.common.password') }}
            </button>
            <button
              class="chip"
              :class="{ 'chip-active': form.authType === 'key' }"
              type="button"
              @click="form.authType = 'key'"
            >
              <MdiIcon :path="mdiKey" :size="15" />
              {{ t('hosts.common.privateKey') }}
            </button>
          </div>
        </div>

        <div v-if="form.authType === 'password'">
          <label class="label">{{ t('hosts.hostForm.fields.sshPassword') }}</label>
          <input
            v-model="form.password"
            class="input"
            type="password"
            autocomplete="new-password"
            :placeholder="
              host?.hasPassword
                ? t('hosts.hostForm.placeholders.passwordStored')
                : t('hosts.hostForm.placeholders.password')
            "
          />
          <p class="field-hint">{{ t('hosts.hostForm.hints.password') }}</p>
        </div>

        <template v-else>
          <div>
            <label class="label">{{ t('hosts.hostForm.fields.privateKey') }}</label>
            <textarea
              v-model="form.privateKey"
              class="textarea mono h-32"
              dir="ltr"
              spellcheck="false"
              autocomplete="off"
              :placeholder="
                host?.hasKey
                  ? t('hosts.hostForm.placeholders.keyStored')
                  : '-----BEGIN OPENSSH PRIVATE KEY-----'
              "
            />
          </div>
          <div>
            <label class="label">
              {{ t('hosts.hostForm.fields.passphrase') }}
              <span class="normal-case tracking-normal text-slate-500">{{ t('hosts.common.optional') }}</span>
            </label>
            <input
              v-model="form.passphrase"
              class="input"
              type="password"
              autocomplete="new-password"
              :placeholder="
                host?.hasKey
                  ? t('hosts.hostForm.placeholders.passphraseStored')
                  : t('hosts.hostForm.placeholders.passphrase')
              "
            />
          </div>
        </template>

        <div>
          <label class="label">{{ t('hosts.hostForm.fields.fingerprint') }}</label>
          <input
            v-model="form.hostFingerprint"
            class="input mono text-xs"
            dir="ltr"
            :placeholder="t('hosts.hostForm.placeholders.fingerprint')"
          />
          <p class="field-hint">
            {{ t('hosts.hostForm.hints.fingerprint') }}
          </p>
        </div>
      </template>

      <!-- Test result banner -->
      <div
        v-if="testResult"
        class="flex items-start gap-2.5 rounded-2xl border px-3.5 py-3 text-sm"
        :class="
          testResult.ok
            ? 'border-emerald-400/25 bg-emerald-400/10 text-emerald-200'
            : 'border-rose-400/25 bg-rose-400/10 text-rose-200'
        "
      >
        <MdiIcon :path="testResult.ok ? mdiCheckCircle : mdiAlertCircle" :size="19" class="mt-0.5 flex-none" />
        <div class="min-w-0">
          <p class="font-semibold">{{ testResult.message }}</p>
          <p v-if="testResult.fingerprint" class="mono mt-1 break-all text-[11px] opacity-80" dir="ltr">
            {{ t('hosts.hostForm.testFingerprint', { fingerprint: testResult.fingerprint }) }}
          </p>
        </div>
      </div>

      <button type="submit" class="hidden" />
    </form>

    <template #footer>
      <button class="btn ms-auto" type="button" :disabled="testing" @click="runTest">
        <MdiIcon :path="mdiWifi" :size="16" :class="{ spin: testing }" />
        {{ testing ? t('hosts.hostForm.testing') : t('hosts.hostForm.testConnection') }}
      </button>
      <button class="btn" type="button" :disabled="saving || testing" @click="requestClose">
        {{ t('common.actions.cancel') }}
      </button>
      <button class="btn btn-primary" type="button" :disabled="saving" @click="submit">
        {{ saving ? t('common.unsaved.saving') : host ? t('hosts.hostForm.saveChanges') : t('hosts.hostForm.add') }}
      </button>
    </template>
  </BaseModal>
</template>
