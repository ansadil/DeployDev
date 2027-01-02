<script setup lang="ts">
/**
 * @file Modal for viewing and managing every tag of one Docker image.
 *
 * Shows the full image id, size, digest and container usage, then lists every
 * tag reference with inline actions to rename (retag) or remove it. A tag
 * creation form lets users add additional repository:tag aliases pointing at
 * the same image id. Every successful operation notifies the parent to reload
 * the host image list.
 *
 * @module components/hosts/ImageTagsModal
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T15:40:00Z
 *
 * @changelog
 *   - 2027-01-01T15:40:00Z | by AI Agent | Localized image tag modal labels, validation, confirmations and toasts
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the last image tag before removal deletes the image layers
 *   - 2026-12-31T00:42:51Z | by Eng.Adel Agent | Added an In use badge with container count when the image is referenced by containers
 *   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Created image tags modal with add, inline rename and remove tag actions
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiCheck,
  mdiCheckCircleOutline,
  mdiClose,
  mdiDeleteOutline,
  mdiPencilOutline,
  mdiPlus,
  mdiTagMultipleOutline,
  mdiTagOutline,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { DockerImage } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{
  open: boolean
  hostId: string
  image: DockerImage | null
}>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'changed'): void }>()

const ui = useUiStore()
const { t } = useI18n()

/** New tag reference being typed in the add form. */
const newTag = ref('')
/** Existing tag currently being renamed inline. */
const editingTag = ref('')
/** Draft replacement for the tag being renamed. */
const editDraft = ref('')
/** Operation key currently running, or empty when idle. */
const busy = ref('')
/** Inline validation or backend error message. */
const error = ref('')

/** Title naming the image being managed. */
const title = computed(() => {
  if (!props.image) return t('hosts.imageTags.title')
  return props.image.tags[0] ?? t('hosts.common.untaggedImage', { id: props.image.shortId })
})

/**
 * Parses how many containers currently use the open image.
 *
 * @param {DockerImage} image - Grouped image record.
 * @returns {number} Non-negative container count.
 */
function inUseCount(image: DockerImage): number {
  const count = Number.parseInt(image.containers, 10)
  return Number.isFinite(count) && count > 0 ? count : 0
}

/**
 * Clears transient form state and errors.
 *
 * @returns {void}
 */
function resetState(): void {
  newTag.value = ''
  editingTag.value = ''
  editDraft.value = ''
  busy.value = ''
  error.value = ''
}

watch(
  () => [props.open, props.image?.id] as const,
  ([open]) => {
    if (open) resetState()
  },
  { immediate: true },
)

/**
 * Validates a tag reference string before sending it to Docker.
 *
 * @param {string} value - Candidate reference.
 * @returns {string} Trimmed reference.
 * @throws {Error} When the reference is blank or contains whitespace.
 */
function validateTag(value: string): string {
  const tag = value.trim()
  if (!tag) throw new Error(t('hosts.imageTags.errors.required'))
  if (/\s/.test(tag)) throw new Error(t('hosts.imageTags.errors.spaces'))
  return tag
}

/**
 * Adds a new tag pointing at the current image id.
 *
 * @returns {Promise<void>} Resolves after the tag is created and the list refreshed.
 */
async function addTag(): Promise<void> {
  if (!props.image || busy.value) return
  error.value = ''
  let tag = ''
  try {
    tag = validateTag(newTag.value)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : String(e)
    return
  }
  if (props.image.tags.includes(tag)) {
    error.value = t('hosts.imageTags.errors.exists', { tag })
    return
  }
  busy.value = 'add'
  try {
    await api.tagImage(props.hostId, props.image.id, tag)
    ui.toast(t('hosts.imageTags.tagged', { tag }), 'success')
    newTag.value = ''
    emit('changed')
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = ''
  }
}

/**
 * Starts inline editing for one tag reference.
 *
 * @param {string} tag - Existing tag to rename.
 * @returns {void}
 */
function startEdit(tag: string): void {
  if (busy.value) return
  error.value = ''
  editingTag.value = tag
  editDraft.value = tag
}

/**
 * Cancels inline tag editing.
 *
 * @returns {void}
 */
function cancelEdit(): void {
  editingTag.value = ''
  editDraft.value = ''
  error.value = ''
}

/**
 * Saves the inline tag rename by applying the new tag and untagging the old one.
 *
 * @returns {Promise<void>} Resolves after the retag succeeds and the list refreshes.
 */
async function saveEdit(): Promise<void> {
  if (!props.image || !editingTag.value || busy.value) return
  error.value = ''
  let next = ''
  try {
    next = validateTag(editDraft.value)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : String(e)
    return
  }
  if (next === editingTag.value) {
    cancelEdit()
    return
  }
  if (props.image.tags.includes(next)) {
    error.value = t('hosts.imageTags.errors.exists', { tag: next })
    return
  }
  busy.value = 'edit'
  try {
    await api.retagImage(props.hostId, editingTag.value, next)
    ui.toast(t('hosts.imageTags.retagged', { from: editingTag.value, to: next }), 'success')
    cancelEdit()
    emit('changed')
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = ''
  }
}

/**
 * Confirms and removes one tag reference from the image.
 *
 * @param {string} tag - Tag reference to remove.
 * @returns {Promise<void>} Resolves after removal and parent refresh.
 */
async function removeTag(tag: string): Promise<void> {
  if (!props.image || busy.value) return
  const last = props.image.tags.length <= 1
  const ok = await ui.confirm({
    title: t('hosts.imageTags.removeTitle', { tag }),
    message: last ? t('hosts.imageTags.removeMessageLast') : t('hosts.imageTags.removeMessageOther'),
    confirmLabel: t('hosts.imageTags.removeConfirm'),
    ...(last ? { requireText: tag } : {}),
  })
  if (!ok) return
  error.value = ''
  busy.value = 'remove'
  try {
    await api.untagImage(props.hostId, tag)
    ui.toast(t('hosts.imageTags.removed', { tag }), 'success')
    if (editingTag.value === tag) cancelEdit()
    emit('changed')
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = ''
  }
}
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="t('hosts.imageTags.subtitle')"
    :icon="mdiTagMultipleOutline"
    width="max-w-2xl"
    :dismissible="!busy"
    @close="emit('close')"
  >
    <div v-if="image" class="space-y-4">
      <section class="glass-inset grid grid-cols-1 gap-3 px-4 py-3 md:grid-cols-3">
        <div class="min-w-0 md:col-span-2">
          <p class="label">{{ t('hosts.imageTags.fields.imageId') }}</p>
          <p class="mono truncate text-[12px] font-semibold text-slate-200" :title="image.id">{{ image.id }}</p>
        </div>
        <div>
          <p class="label">{{ t('hosts.imageTags.fields.size') }}</p>
          <p class="text-[13px] font-bold text-white">{{ image.size || '—' }}</p>
        </div>
        <div>
          <p class="label">{{ t('hosts.imageTags.fields.containers') }}</p>
          <div class="flex flex-wrap items-center gap-1.5">
            <p class="text-[13px] font-bold text-white">{{ inUseCount(image) }}</p>
            <span v-if="inUseCount(image) > 0" class="pill pill-success pill-sm">
              <MdiIcon :path="mdiCheckCircleOutline" :size="11" />
              {{ t('hosts.common.inUse') }}
            </span>
          </div>
        </div>
        <div>
          <p class="label">{{ t('hosts.imageTags.fields.created') }}</p>
          <p class="text-[12.5px] text-slate-300">{{ image.created || t('common.status.unknown') }}</p>
        </div>
        <div class="min-w-0">
          <p class="label">{{ t('hosts.imageTags.fields.digest') }}</p>
          <p class="mono truncate text-[11.5px] text-slate-300" :title="image.digest">{{ image.digest || '—' }}</p>
        </div>
      </section>

      <section class="space-y-2">
        <div class="flex items-center justify-between px-0.5">
          <p class="text-sm font-bold text-white">{{ t('hosts.imageTags.tagsTitle') }}</p>
          <span class="text-[11.5px] text-slate-400">{{ t(image.tags.length === 1 ? 'hosts.imageTags.countOne' : 'hosts.imageTags.countMany', { count: image.tags.length }) }}</span>
        </div>

        <div v-if="image.tags.length === 0" class="glass-inset px-4 py-5 text-center text-xs text-slate-400">
          {{ t('hosts.imageTags.empty') }}
        </div>

        <article
          v-for="tag in image.tags"
          :key="tag"
          class="glass-inset flex flex-wrap items-center gap-2 px-3.5 py-2.5"
        >
          <template v-if="editingTag === tag">
            <MdiIcon :path="mdiTagOutline" :size="16" class="flex-none text-amber-300" />
            <input
              v-model="editDraft"
              class="input mono min-w-[180px] flex-1 py-1.5 text-[12.5px]"
              placeholder="repo/name:tag"
              :disabled="busy === 'edit'"
              autofocus
              @keydown.enter.prevent="saveEdit"
              @keydown.esc.prevent="cancelEdit"
            />
            <button class="btn btn-primary btn-sm" type="button" :disabled="busy === 'edit'" @click="saveEdit">
              <MdiIcon :path="mdiCheck" :size="14" />
              {{ busy === 'edit' ? t('hosts.imageTags.saving') : t('common.actions.save') }}
            </button>
            <button class="btn btn-ghost btn-sm" type="button" :disabled="busy === 'edit'" @click="cancelEdit">
              <MdiIcon :path="mdiClose" :size="14" />
              {{ t('common.actions.cancel') }}
            </button>
          </template>
          <template v-else>
            <MdiIcon :path="mdiTagOutline" :size="16" class="flex-none text-sky-300" />
            <span class="mono min-w-0 flex-1 break-all text-[12.5px] font-semibold text-slate-100">{{ tag }}</span>
            <button
              class="btn btn-ghost btn-sm"
              type="button"
              :disabled="!!busy"
              :title="t('hosts.imageTags.editTitle')"
              @click="startEdit(tag)"
            >
              <MdiIcon :path="mdiPencilOutline" :size="14" />
              {{ t('common.actions.edit') }}
            </button>
            <button
              class="btn btn-ghost btn-danger-ghost btn-sm"
              type="button"
              :disabled="!!busy"
              :title="t('hosts.imageTags.removeButtonTitle')"
              @click="removeTag(tag)"
            >
              <MdiIcon :path="mdiDeleteOutline" :size="14" />
              {{ t('common.actions.remove') }}
            </button>
          </template>
        </article>
      </section>

      <section class="glass-inset space-y-2 p-3.5">
        <label class="label" for="image-new-tag">{{ t('hosts.imageTags.addLabel') }}</label>
        <div class="flex flex-wrap items-center gap-2">
          <MdiIcon :path="mdiTagMultipleOutline" :size="16" class="flex-none text-slate-400" />
          <input
            id="image-new-tag"
            v-model="newTag"
            class="input mono min-w-[200px] flex-1"
            placeholder="myrepo/myimage:v1.2.3"
            :disabled="!!busy"
            @keydown.enter.prevent="addTag"
          />
          <button class="btn btn-primary btn-sm" type="button" :disabled="!!busy || !newTag.trim()" @click="addTag">
            <MdiIcon :path="mdiPlus" :size="14" />
            {{ busy === 'add' ? t('hosts.imageTags.adding') : t('hosts.imageTags.addButton') }}
          </button>
        </div>
        <p class="field-hint">
          {{ t('hosts.imageTags.addHintBefore') }}
          <span class="mono">registry:5000/app:version</span>{{ t('hosts.imageTags.addHintAfter') }}
        </p>
      </section>

      <div
        v-if="error"
        class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-[12.5px] text-rose-200"
      >
        <MdiIcon :path="mdiTagOutline" :size="16" class="mt-0.5 flex-none" />
        <p class="min-w-0 break-words">{{ error }}</p>
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" :disabled="!!busy" @click="emit('close')">{{ t('common.actions.close') }}</button>
    </template>
  </BaseModal>
</template>
