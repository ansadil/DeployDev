<script setup lang="ts">
/**
 * @file Host images panel with grouped tags, pull, import, export and tag editing.
 *
 * Lists local images grouped by full image id so every tag pointing at the same
 * layers appears on one card. Supports pulling images with streamed progress,
 * importing `.tar` archives (docker load), exporting images to local archives
 * (docker save), cloning images to another configured host (skipping existing
 * images there), removing images and opening a tags modal to view, add, rename
 * and remove individual tag references.
 *
 * @module components/hosts/ImagesPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T15:35:00Z
 *
 * @changelog
 *   - 2027-01-01T15:35:00Z | by AI Agent | Localized images panel labels, placeholders, dialogs, toasts and confirmations with vue-i18n catalog keys
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the image label before removing an image from a host
 *   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Added a Clone action and clone modal integration for copying images to another host
 *   - 2026-12-31T00:42:51Z | by Eng.Adel Agent | Added an In use label with container count on images that are referenced by containers
 *   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Grouped images with all tags, added archive import/export actions and tag management modal integration
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created images panel with search, streamed pull and removal
 */
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiCheckCircleOutline,
  mdiContentDuplicate,
  mdiDeleteOutline,
  mdiDownload,
  mdiImageOutline,
  mdiImport,
  mdiMagnify,
  mdiRefresh,
  mdiTagMultipleOutline,
  mdiTagOutline,
  mdiTrayArrowUp,
} from '@mdi/js'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'
import CloneImageModal from '@/components/hosts/CloneImageModal.vue'
import ImageTagsModal from '@/components/hosts/ImageTagsModal.vue'
import LogModal from '@/components/ui/LogModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useOperation } from '@/composables/useOperation'
import * as api from '@/lib/api'
import { shortId } from '@/lib/format'
import type { DockerImage } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ hostId: string }>()

const app = useAppStore()
const ui = useUiStore()
const pullOp = useOperation()
const { t } = useI18n()

/** Raw image rows from Docker. */
const rows = ref<Record<string, unknown>[]>([])
/** Whether the list is loading. */
const loading = ref(true)
/** Load error text. */
const loadError = ref('')
/** Free text filter. */
const query = ref('')
/** Image reference being pulled. */
const pullRef = ref('')
/** Image id being removed. */
const busyId = ref('')
/** Archive operation in progress: `import` or the exporting image id. */
const archiveBusy = ref('')
/** Whether the tags modal is open. */
const tagsOpen = ref(false)
/** Image id whose tags are being managed. */
const tagsImageId = ref('')
/** Whether the clone modal is open. */
const cloneOpen = ref(false)
/** Image id selected for cloning. */
const cloneImageId = ref('')

/**
 * Reads a string field from a raw Docker JSON row trying several key casings.
 *
 * @private
 * @param {Record<string, unknown>} row - Raw row.
 * @param {string[]} keys - Candidate keys.
 * @returns {string} First non-empty string value.
 */
function field(row: Record<string, unknown>, ...keys: string[]): string {
  for (const key of keys) {
    const value = row[key]
    if (value !== undefined && value !== null && value !== '') return String(value)
  }
  return ''
}

/** Images grouped by image id with every tag reference collected. */
const images = computed<DockerImage[]>(() => {
  const groups = new Map<string, DockerImage>()
  for (const row of rows.value) {
    const id = field(row, 'ID', 'Id')
    const repo = field(row, 'Repository')
    const tag = field(row, 'Tag')
    const key = id || `${repo}:${tag}`
    let group = groups.get(key)
    if (!group) {
      const digest = field(row, 'Digest')
      group = {
        id,
        shortId: shortId(id, 20),
        tags: [],
        digest: digest === '<none>' ? '' : digest,
        size: field(row, 'Size'),
        created: field(row, 'CreatedSince', 'CreatedAt'),
        containers: field(row, 'Containers'),
      }
      groups.set(key, group)
    }
    if (repo && repo !== '<none>' && tag && tag !== '<none>') {
      const ref = `${repo}:${tag}`
      if (!group.tags.includes(ref)) group.tags.push(ref)
    }
  }
  return [...groups.values()]
})

/** Images matching the search query across every tag, id and digest. */
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return images.value
  return images.value.filter(
    (img) =>
      img.tags.some((tag) => tag.toLowerCase().includes(q)) ||
      img.id.toLowerCase().includes(q) ||
      img.shortId.toLowerCase().includes(q) ||
      img.digest.toLowerCase().includes(q),
  )
})

/** Number of tag references across all images. */
const tagCount = computed(() => images.value.reduce((sum, img) => sum + img.tags.length, 0))

/** Image list summary line. */
const summary = computed(() => {
  const imagePart =
    images.value.length === 1
      ? t('hosts.images.summaryImageOne', { count: images.value.length })
      : t('hosts.images.summaryImageMany', { count: images.value.length })
  const tagPart =
    tagCount.value === 1
      ? t('hosts.images.summaryTagOne', { count: tagCount.value })
      : t('hosts.images.summaryTagMany', { count: tagCount.value })
  return `${imagePart} · ${tagPart}`
})

/** Image currently targeted by the tags modal. */
const tagsImage = computed<DockerImage | null>(
  () => images.value.find((img) => img.id === tagsImageId.value) ?? null,
)

/** Image currently targeted by the clone modal. */
const cloneTarget = computed<DockerImage | null>(
  () => images.value.find((img) => img.id === cloneImageId.value) ?? null,
)

/** Whether another configured host exists to clone images into. */
const hasCloneTargets = computed(() => app.hosts.some((host) => host.id !== props.hostId))

/**
 * Returns a human-readable label for an image card.
 *
 * @param {DockerImage} img - Grouped image record.
 * @returns {string} First tag reference or an untagged placeholder.
 */
function labelFor(img: DockerImage): string {
  return img.tags[0] ?? t('hosts.common.untaggedImage', { id: img.shortId })
}

/**
 * Parses the number of containers currently using an image.
 *
 * Docker reports the `Containers` column as a string and may emit an empty or
 * non-numeric placeholder on older versions, so the value is safely coerced.
 *
 * @param {DockerImage} img - Grouped image record.
 * @returns {number} Non-negative container count.
 */
function inUseCount(img: DockerImage): number {
  const count = Number.parseInt(img.containers, 10)
  return Number.isFinite(count) && count > 0 ? count : 0
}

/**
 * Loads the image list from the host.
 *
 * @returns {Promise<void>} Resolves when loaded.
 */
async function load(): Promise<void> {
  loading.value = true
  loadError.value = ''
  try {
    rows.value = await api.listImages(props.hostId)
  } catch (e: unknown) {
    loadError.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

/**
 * Pulls an image while streaming progress into the log modal.
 *
 * @returns {Promise<void>} Resolves when the pull finishes or fails.
 */
async function pull(): Promise<void> {
  const reference = pullRef.value.trim()
  if (!reference) {
    ui.toast(t('hosts.images.errors.pullRequired'), 'error')
    return
  }
  const had = images.value.some((img) => img.tags.includes(reference))
  await pullOp.run(t('hosts.images.pullTitle', { reference }), 'docker pull', (opId, onChunk) =>
    api.pullImage(props.hostId, reference, opId, onChunk),
  )
  await load()
  const has = images.value.some((img) => img.tags.includes(reference))
  if (has && !had) {
    ui.toast(t('hosts.images.pulled', { reference }), 'success')
    pullRef.value = ''
  } else if (has) {
    ui.toast(t('hosts.images.upToDate', { reference }), 'success')
  }
}

/**
 * Opens the tags management modal for an image.
 *
 * @param {DockerImage} img - Grouped image record.
 * @returns {void}
 */
function openTags(img: DockerImage): void {
  tagsImageId.value = img.id
  tagsOpen.value = true
}

/**
 * Closes the tags management modal.
 *
 * @returns {void}
 */
function closeTags(): void {
  tagsOpen.value = false
  tagsImageId.value = ''
}

/**
 * Reloads images after a tag operation and closes the modal if the image was deleted.
 *
 * @returns {Promise<void>} Resolves when refreshed.
 */
async function onTagsChanged(): Promise<void> {
  await load()
  if (tagsOpen.value && !images.value.some((img) => img.id === tagsImageId.value)) {
    closeTags()
  }
}

/**
 * Opens the clone modal for an image.
 *
 * @param {DockerImage} img - Grouped image record to clone.
 * @returns {void}
 */
function openClone(img: DockerImage): void {
  cloneImageId.value = img.id
  cloneOpen.value = true
}

/**
 * Closes the clone modal and clears the selected image.
 *
 * @returns {void}
 */
function closeClone(): void {
  cloneOpen.value = false
  cloneImageId.value = ''
}

/**
 * Picks a local Docker archive and imports its images into the host.
 *
 * @returns {Promise<void>} Resolves when the import finishes or is cancelled.
 */
async function importImage(): Promise<void> {
  if (archiveBusy.value) return
  try {
    const selected = await openDialog({
      title: t('hosts.images.dialogs.importTitle'),
      multiple: false,
      filters: [{ name: t('hosts.images.dialogs.importFilter'), extensions: ['tar', 'tar.gz', 'tgz'] }],
    })
    if (!selected || Array.isArray(selected)) return
    archiveBusy.value = 'import'
    const result = await api.importImage(props.hostId, selected)
    const first = result.split(/\r?\n/).find((line) => line.trim().length > 0)?.trim() ?? ''
    ui.toast(first ? t('hosts.images.importedFirst', { line: first }) : t('hosts.images.imported'), 'success')
    await load()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    archiveBusy.value = ''
  }
}

/**
 * Exports an image to a user-chosen local `.tar` archive.
 *
 * Uses the image's first tag reference when present, otherwise the image id.
 *
 * @param {DockerImage} img - Grouped image record.
 * @returns {Promise<void>} Resolves when the export finishes or is cancelled.
 */
async function exportImage(img: DockerImage): Promise<void> {
  if (archiveBusy.value) return
  const source = img.tags[0] ?? img.id
  const suggested = `${source.replace(/[^a-zA-Z0-9._-]+/g, '_')}.tar`
  try {
    const destination = await saveDialog({
      title: t('hosts.images.dialogs.exportTitle'),
      defaultPath: suggested,
      filters: [{ name: t('hosts.images.dialogs.exportFilter'), extensions: ['tar'] }],
    })
    if (!destination) return
    archiveBusy.value = img.id
    const result = await api.exportImage(props.hostId, source, destination)
    ui.toast(result || t('hosts.images.exported', { reference: source }), 'success')
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    archiveBusy.value = ''
  }
}

/**
 * Confirms and removes an image from the host.
 *
 * @param {DockerImage} img - Grouped image record.
 * @returns {Promise<void>} Resolves when removed.
 */
async function remove(img: DockerImage): Promise<void> {
  const label = labelFor(img)
  const ok = await ui.confirm({
    title: t('hosts.images.removeTitle', { label }),
    message:
      img.tags.length > 1
        ? t('hosts.images.removeMessageMany', { count: img.tags.length })
        : t('hosts.images.removeMessageOne'),
    confirmLabel: t('hosts.images.removeConfirm'),
    requireText: label,
  })
  if (!ok) return
  busyId.value = img.id
  try {
    await api.removeImage(props.hostId, img.id, true)
    ui.toast(t('hosts.images.removed', { label }), 'success')
    await load()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    busyId.value = ''
  }
}

onMounted(load)
</script>

<template>
  <div class="space-y-3">
    <div class="glass-soft flex flex-wrap items-center gap-2 p-3">
      <div class="relative min-w-[200px] flex-1">
        <MdiIcon :path="mdiMagnify" :size="17" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-500" />
        <input
          v-model="query"
          class="input pl-9"
          :placeholder="t('hosts.images.filterPlaceholder')"
        />
      </div>
      <span class="px-1 text-xs font-semibold text-slate-400">{{ summary }}</span>
      <button class="btn btn-sm" type="button" :disabled="loading" @click="load">
        <MdiIcon :path="mdiRefresh" :size="15" :class="{ spin: loading }" />
        {{ t('common.actions.refresh') }}
      </button>
      <button class="btn btn-sm" type="button" :disabled="!!archiveBusy" :title="t('hosts.images.importTitle')" @click="importImage">
        <MdiIcon :path="archiveBusy === 'import' ? mdiRefresh : mdiImport" :size="15" :class="{ spin: archiveBusy === 'import' }" />
        {{ archiveBusy === 'import' ? t('hosts.images.importing') : t('hosts.images.import') }}
      </button>
    </div>

    <div class="glass-soft flex flex-wrap items-center gap-2 p-3">
      <div class="flex min-w-0 flex-1 items-center gap-2">
        <MdiIcon :path="mdiDownload" :size="17" class="flex-none text-slate-500" />
        <input
          v-model="pullRef"
          class="input mono min-w-[180px] flex-1"
          :placeholder="t('hosts.images.pullPlaceholder')"
          @keydown.enter="pull"
        />
      </div>
      <button class="btn btn-primary btn-sm" type="button" :disabled="pullOp.running.value" @click="pull">
        <MdiIcon :path="mdiDownload" :size="16" />
        {{ t('hosts.images.pull') }}
      </button>
    </div>

    <div v-if="loadError" class="rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-sm text-rose-200">
      {{ loadError }}
    </div>

    <div v-if="loading" class="glass-soft flex items-center justify-center gap-2 py-12 text-sm text-slate-400">
      <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
      {{ t('hosts.images.loading') }}
    </div>

    <div v-else-if="filtered.length === 0" class="glass-soft flex flex-col items-center gap-2 py-12 text-center">
      <MdiIcon :path="mdiImageOutline" :size="30" class="text-slate-500" />
      <p class="text-sm font-semibold text-slate-300">
        {{ images.length === 0 ? t('hosts.images.emptyNone') : t('hosts.images.emptyFilter') }}
      </p>
      <p class="text-xs text-slate-500">{{ t('hosts.images.emptyHint') }}</p>
    </div>

    <div v-else class="space-y-2">
      <article
        v-for="img in filtered"
        :key="img.id"
        class="glass-soft flex flex-wrap items-center gap-3 p-4"
      >
        <div class="flex h-10 w-10 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-300">
          <MdiIcon :path="mdiImageOutline" :size="20" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <p class="mono truncate text-sm font-bold text-white">
              {{ img.tags[0] ?? t('hosts.images.untaggedShort', { id: img.shortId }) }}
            </p>
            <span
              v-if="inUseCount(img) > 0"
              class="pill pill-success pill-sm"
              :title="inUseCount(img) === 1
                ? t('hosts.images.usedByOne', { count: inUseCount(img) })
                : t('hosts.images.usedByMany', { count: inUseCount(img) })"
            >
              <MdiIcon :path="mdiCheckCircleOutline" :size="11" />
              {{ t('hosts.images.inUseCount', { count: inUseCount(img) }) }}
            </span>
            <span v-if="img.tags.length > 1" class="pill pill-accent pill-sm">{{ t('hosts.images.tagsCount', { count: img.tags.length }) }}</span>
            <span v-if="img.tags.length === 0" class="pill pill-warn pill-sm">{{ t('hosts.images.untagged') }}</span>
          </div>

          <div v-if="img.tags.length" class="mt-1.5 flex flex-wrap gap-1.5">
            <span v-for="tag in img.tags" :key="tag" class="chip chip-tag">
              <MdiIcon :path="mdiTagOutline" :size="11" />
              {{ tag }}
            </span>
          </div>

          <p class="mono mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11.5px] text-slate-500">
            <span>{{ img.shortId }}</span>
            <span v-if="img.digest">{{ t('hosts.images.digest', { digest: img.digest.replace(/^sha256:/, '').slice(0, 16) }) }}</span>
            <span>· {{ img.created || t('hosts.common.unknownAge') }}</span>
          </p>
        </div>

        <div class="flex flex-none flex-wrap items-center gap-1.5">
          <span class="pill">{{ img.size || '—' }}</span>
          <button
            class="btn btn-sm"
            type="button"
            :title="t('hosts.images.tagsTitle')"
            @click="openTags(img)"
          >
            <MdiIcon :path="mdiTagMultipleOutline" :size="15" />
            {{ t('hosts.images.tags') }}
          </button>
          <button
            class="btn btn-sm"
            type="button"
            :disabled="!!archiveBusy || busyId === img.id || !hasCloneTargets"
            :title="hasCloneTargets ? t('hosts.images.cloneTitle') : t('hosts.images.cloneNoTargets')"
            @click="openClone(img)"
          >
            <MdiIcon :path="mdiContentDuplicate" :size="15" />
            {{ t('hosts.images.clone') }}
          </button>
          <button
            class="btn btn-sm"
            type="button"
            :disabled="!!archiveBusy"
            :title="img.tags.length ? t('hosts.images.exportTitle', { tag: img.tags[0] }) : t('hosts.images.exportUntaggedTitle')"
            @click="exportImage(img)"
          >
            <MdiIcon
              :path="archiveBusy === img.id ? mdiRefresh : mdiTrayArrowUp"
              :size="15"
              :class="{ spin: archiveBusy === img.id }"
            />
            {{ archiveBusy === img.id ? t('hosts.images.exporting') : t('hosts.images.export') }}
          </button>
          <button
            class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
            type="button"
            :title="t('hosts.images.removeButtonTitle')"
            :disabled="busyId === img.id || !!archiveBusy"
            @click="remove(img)"
          >
            <MdiIcon :path="mdiDeleteOutline" :size="16" />
          </button>
        </div>
      </article>
    </div>

    <ImageTagsModal
      :open="tagsOpen"
      :host-id="hostId"
      :image="tagsImage"
      @close="closeTags"
      @changed="onTagsChanged"
    />

    <CloneImageModal
      :open="cloneOpen"
      :source-host-id="hostId"
      :image="cloneTarget"
      @close="closeClone"
    />

    <LogModal
      :open="pullOp.open.value"
      :title="pullOp.title.value"
      :subtitle="pullOp.subtitle.value"
      :chunks="pullOp.chunks.value"
      :running="pullOp.running.value"
      :error="pullOp.error.value"
      @cancel="pullOp.cancel"
      @close="pullOp.close"
    />
  </div>
</template>
