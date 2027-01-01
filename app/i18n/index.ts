/**
 * @file Vue I18n setup with English and Arabic message catalogs and RTL helpers.
 *
 * Creates the shared vue-i18n instance, exposes a reactive locale ref and a
 * `t` helper for non-component modules, and synchronizes the document `lang`
 * and `dir` attributes with the active locale so Arabic renders right-to-left.
 *
 * @module i18n
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T07:56:36Z
 *
 * @changelog
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created vue-i18n setup with English and Arabic catalogs, locale persistence helper and document direction updates
 */
import { ref } from 'vue'
import { createI18n } from 'vue-i18n'
import type { AppLanguage } from '@/lib/types'
import commonEn from './messages/en/common'
import settingsEn from './messages/en/settings'
import uiEn from './messages/en/ui'
import dashboardEn from './messages/en/dashboard'
import hostsEn from './messages/en/hosts'
import projectsEn from './messages/en/projects'
import commonAr from './messages/ar/common'
import settingsAr from './messages/ar/settings'
import uiAr from './messages/ar/ui'
import dashboardAr from './messages/ar/dashboard'
import hostsAr from './messages/ar/hosts'
import projectsAr from './messages/ar/projects'

/** Active application locale shared with reactive computations. */
export const locale = ref<AppLanguage>('en')

/** Shared vue-i18n instance. */
export const i18n = createI18n({
  legacy: false,
  locale: 'en',
  fallbackLocale: 'en',
  messages: {
    en: {
      common: commonEn,
      settings: settingsEn,
      ui: uiEn,
      dashboard: dashboardEn,
      hosts: hostsEn,
      projects: projectsEn,
    },
    ar: {
      common: commonAr,
      settings: settingsAr,
      ui: uiAr,
      dashboard: dashboardAr,
      hosts: hostsAr,
      projects: projectsAr,
    },
  },
})

/**
 * Applies the active locale to the document root.
 *
 * @private
 * @param {AppLanguage} next - Active language code.
 * @returns {void}
 */
function applyDocumentLocale(next: AppLanguage): void {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.lang = next
  root.dir = next === 'ar' ? 'rtl' : 'ltr'
  root.dataset.lang = next
}

/**
 * Switches the active locale, applying text direction to the document root.
 *
 * @param {AppLanguage} next - Target language code (`en` or `ar`).
 * @returns {void}
 */
export function setLocale(next: AppLanguage): void {
  const code: AppLanguage = next === 'ar' ? 'ar' : 'en'
  locale.value = code
  ;(i18n.global.locale as unknown as { value: string }).value = code
  applyDocumentLocale(code)
}

/**
 * Translates a message key using the global composer and tracks locale changes.
 *
 * Used by stores, formatters and other non-component modules that cannot call
 * `useI18n()`.
 *
 * @param {string} key - Dot separated message key.
 * @param {Record<string, unknown>} [named] - Optional interpolation values.
 * @returns {string} Translated message, or the key when missing.
 */
export function t(key: string, named?: Record<string, unknown>): string {
  // Read the locale ref so reactive callers re-evaluate after a language switch.
  void locale.value
  const translate = i18n.global.t as (messageKey: string, values?: Record<string, unknown>) => string
  return named ? translate(key, named) : translate(key)
}

/**
 * Returns the active language code.
 *
 * @returns {AppLanguage} Active language code.
 */
export function currentLocale(): AppLanguage {
  return locale.value
}

applyDocumentLocale(locale.value)
