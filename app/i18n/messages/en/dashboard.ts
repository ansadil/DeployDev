/**
 * @file English dashboard messages.
 *
 * @module i18n/messages/en/dashboard
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T07:56:36Z
 *
 * @changelog
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created English dashboard message catalog
 */
export default {
  hero: {
    badge: 'Control center',
    title: 'Deploy stacks to any Docker host from one glass cockpit.',
    subtitle:
      'Keep compose files and env variants together, deploy the whole project or a single service, follow live logs and watch every container state refresh automatically.',
    newProject: 'New project',
    manageHosts: 'Manage hosts',
    refreshEverything: 'Refresh everything',
  },
  stats: {
    hostsOnline: 'Hosts online',
    enginesResponding: 'Docker engines responding',
    projects: 'Projects',
    servicesDefined: '{count} services defined',
    envFiles: 'Env files',
    variantsReady: 'Variants ready to deploy',
    recentWins: 'Recent wins',
    successfulOps: 'Successful recent operations',
  },
  hosts: {
    title: 'Host health',
    subtitle: 'Live Docker daemon availability',
    viewAll: 'View all →',
    emptyTitle: 'No hosts connected',
    emptyHint: 'Connect the local Docker engine or an SSH server to begin managing containers.',
    addHost: 'Add a host',
    localSocket: 'Local Docker socket',
    checking: 'checking',
  },
  projects: {
    title: 'Projects',
    subtitle: 'Jump straight into a stack workspace',
    viewAll: 'View all →',
    emptyTitle: 'No projects yet',
    emptyHint:
      'A project bundles compose YAML, env variants and deployment history. Create one to deploy with a single click.',
    createProject: 'Create a project',
    servicesCount: '{count} services',
    fallbackName: 'Project',
  },
  recent: {
    title: 'Recent deployments',
    subtitle: 'Latest deploy and lifecycle operations across every project',
    refreshTitle: 'Refresh',
    emptyTitle: 'Nothing deployed yet',
    emptyHint: 'Every deploy, pull and lifecycle action will appear here with its duration and result.',
  },
}
