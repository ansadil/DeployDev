/**
 * @file English settings view and app lock card messages.
 *
 * @module i18n/messages/en/settings
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T07:56:36Z
 *
 * @changelog
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created English settings message catalog
 */
export default {
  header: {
    title: 'Settings',
    subtitle: 'Workspace defaults, appearance, app lock and local data behavior.',
    discard: 'Discard',
    saving: 'Saving…',
    save: 'Save settings',
  },
  general: {
    title: 'Workspace defaults',
    subtitle: 'Where managed files land and how often live state refreshes.',
    baseDirLabel: 'Base directory on hosts',
    baseDirHint:
      'New projects use {projectsPath} and new stacks use {stacksPath} by default. Existing items keep their paths.',
    pollLabel: 'Live polling interval',
    pollHint: 'Used for host availability, container stats and compose service status while visible.',
    poll2: 'Every 2 seconds (snappy)',
    poll3: 'Every 3 seconds',
    poll5: 'Every 5 seconds (balanced)',
    poll10: 'Every 10 seconds',
    poll15: 'Every 15 seconds',
    poll30: 'Every 30 seconds (low traffic)',
    logLinesLabel: 'Default log history lines',
    logLinesHint: 'Tail length requested when following container or service logs (50 – 5000).',
    confirmLabel: 'Confirm destructive actions',
    confirmHint:
      'Ask before removing containers, images, volumes, networks, project services or deleting records.',
  },
  appearance: {
    title: 'Appearance',
    subtitle:
      'Switch between dark and light glass themes, pick the accent that recolors highlights, buttons and glows, and choose the interface language.',
    themeLabel: 'Color theme',
    themeDark: 'Dark',
    themeDarkHint: 'Deep glass surfaces with neon accents',
    themeLight: 'Light',
    themeLightHint: 'Frosted white surfaces with soft tints',
    accentLabel: 'Accent palette',
    accentCyan: 'Cyan',
    accentViolet: 'Violet',
    accentEmerald: 'Emerald',
    accentAmber: 'Amber',
    accentRose: 'Rose',
    languageLabel: 'Interface language',
    languageEnglish: 'English',
    languageEnglishHint: 'Left-to-right interface with English labels',
    languageArabic: 'العربية',
    languageArabicHint: 'واجهة من اليمين إلى اليسار بتسميات عربية',
    typographyNote:
      'Typography uses locally bundled Inter Variable and JetBrains Mono Variable; icons come from the locally bundled Material Design Icons path set. No frontend assets are loaded from a CDN.',
  },
  preview: {
    primary: 'Primary action',
    secondary: 'Secondary',
    accentPill: 'accent pill',
    running: 'running',
    failed: 'failed',
  },
  toasts: {
    baseDirRequired: 'Base directory is required',
    saved: 'Settings saved',
    loadFailed: 'Could not load settings: {error}',
  },
  lock: {
    title: 'App lock',
    subtitle: 'Require your password before DeployDev opens on this computer.',
    enabled: 'Enabled',
    off: 'Off',
    newPasswordLabel: 'New app password',
    newPasswordPlaceholder: 'At least 8 characters',
    confirmPasswordLabel: 'Confirm password',
    confirmPasswordPlaceholder: 'Repeat the password',
    hidePassword: 'Hide password',
    showPassword: 'Show password',
    hint: 'Use 8 to 128 characters. The password is hashed with Argon2 and stored in the local database; the plain password is never saved or shown again. DeployDev will lock on startup and whenever you choose Lock app.',
    enabling: 'Enabling…',
    enable: 'Enable app lock',
    sessionNote: 'The current session stays unlocked after enabling.',
    validationTooShort: 'Password must be at least 8 characters',
    validationTooLong: 'Password must be at most 128 characters',
    validationMismatch: 'Passwords do not match',
    currentRequired: 'Enter your current password',
    sameAsCurrent: 'New password must be different from the current password',
    enabledToast: 'App lock enabled. DeployDev will ask for this password on startup.',
    passwordUpdatedToast: 'App password updated',
    disabledToast: 'App lock disabled and the stored password was removed',
    activeTitle: 'Password protection is active',
    activeText: 'DeployDev starts locked and unloads workspace data until you enter the password.',
    lockNow: 'Lock now',
    changePassword: 'Change password',
    disable: 'Disable app lock',
    changeTitle: 'Change app password',
    currentPasswordLabel: 'Current password',
    currentPasswordPlaceholder: 'Verify your current password',
    newPasswordTitle: 'New password',
    confirmNewPasswordLabel: 'Confirm new password',
    repeatNewPasswordPlaceholder: 'Repeat the new password',
    updating: 'Updating…',
    updatePassword: 'Update password',
    disableTitle: 'Disable app lock',
    disableText:
      'Disabling removes the stored password. DeployDev will open without asking for one until app lock is enabled again.',
    disabling: 'Disabling…',
  },
  data: {
    title: 'Local data & credentials',
    subtitle: 'Everything stays on this computer; secrets never reach the frontend.',
    sqliteTitle: 'SQLite database',
    sqliteText:
      'Hosts, projects, compose YAML, env files, managed stacks, deployments, logs and the hashed app lock password are stored in {file} inside the app data directory.',
    vaultTitle: 'Encrypted vault',
    vaultText:
      'SSH passwords and private keys are sealed with AES-256-GCM in {file}. The list commands only report whether a credential is stored.',
    keyTitle: 'Master key & host keys',
    keyText:
      'The vault key lives in the Windows Credential Manager with a locked-down file fallback. SSH host key fingerprints are pinned on first successful test and verified on every connection.',
  },
}
