/**
 * @file English common messages shared across the app shell, stores and formatters.
 *
 * @module i18n/messages/en/common
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T11:25:00Z
 *
 * @changelog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Added type-to-confirm prompt and placeholder messages for critical deletes
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created English common message catalog
 */
export default {
  actions: {
    cancel: 'Cancel',
    confirm: 'Confirm',
    close: 'Close',
    save: 'Save',
    discard: 'Discard',
    delete: 'Delete',
    remove: 'Remove',
    edit: 'Edit',
    add: 'Add',
    create: 'Create',
    open: 'Open',
    refresh: 'Refresh',
    retry: 'Retry',
    back: 'Back',
  },
  confirm: {
    typeToConfirm: 'Type “{name}” to confirm this action.',
    typeToConfirmPlaceholder: '{name}',
  },
  nav: {
    dashboard: 'Dashboard',
    hosts: 'Hosts',
    host: 'Host',
    projects: 'Projects',
    project: 'Project',
    settings: 'Settings',
  },
  status: {
    success: 'Success',
    failed: 'Failed',
    running: 'Running',
    info: 'Info',
    cancelled: 'Cancelled',
    paused: 'Paused',
    online: 'Online',
    offline: 'Offline',
    error: 'Error',
    checking: 'Checking…',
    created: 'Created',
    restarting: 'Restarting',
    exited: 'Exited',
    dead: 'Dead',
    removing: 'Removing',
    unhealthy: 'Unhealthy',
    up: 'Up',
    healthy: 'Healthy',
    unknown: 'Unknown',
  },
  time: {
    justNow: 'just now',
    secondsAgo: '{n}s ago',
    minutesAgo: '{n}m ago',
    hoursAgo: '{n}h ago',
    daysAgo: '{n}d ago',
  },
  duration: {
    ms: '{n}ms',
    seconds: '{n}s',
    minutesSeconds: '{m}m {s}s',
  },
  history: {
    deploy: 'Deploy project',
    deployService: 'Deploy service',
    pull: 'Pull images',
    start: 'Start',
    stop: 'Stop',
    restart: 'Restart',
    recreate: 'Recreate',
    down: 'Down',
    removeService: 'Remove service',
    scale: 'Scale',
  },
  shell: {
    tagline: 'Deploy workspace',
    newProject: 'New project',
    locking: 'Locking…',
    lockApp: 'Lock app',
    hostsOnline: '{online} / {total} online',
    engineNote: 'Local & SSH Docker engines with encrypted credentials.',
    version: 'DeployDev v1.0 · Eng.Adel',
    closeTab: 'Close tab',
    closeOthers: 'Close others',
    refreshData: 'Refresh data',
    couldNotStart: 'Could not start DeployDev',
    starting: 'Starting DeployDev',
    checkingLock: 'Checking app lock and preparing your workspace…',
    couldNotLoadSettings: 'Could not load settings: {error}',
    startupRefreshFailed: 'Startup refresh failed: {error}',
  },
  unsaved: {
    title: 'Unsaved changes',
    subtitle: 'Your edits have not been saved yet.',
    message:
      'If you continue now, the following unsaved text will be lost. Save your changes first, ignore them and continue, or stay on this screen to keep editing.',
    stay: 'Stay',
    ignoreAndGo: 'Ignore & go',
    saveAndGo: 'Save & go',
    saving: 'Saving…',
    saveFailed: '{label} could not be saved. Check the form and try again.',
  },
  log: {
    waitingForOutput: 'Waiting for output…',
    running: 'Running',
    finishedWithErrors: 'Finished with errors',
    finished: 'Finished',
    cancelOperation: 'Cancel operation',
    noOutput: '(no log output)',
  },
  base: {
    close: 'Close',
  },
  host: {
    unknown: 'Unknown host',
  },
  statusPill: {
    unknown: 'unknown',
  },
}
