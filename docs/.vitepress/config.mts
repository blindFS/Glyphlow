import { defineConfig } from 'vitepress'

const base = process.env.SITE_BASE ?? '/'
const siteUrl = (process.env.SITE_URL ?? 'https://blindfs.github.io/Glyphlow').replace(/\/$/, '')

const referenceSidebar = [
  {
    text: 'Reference',
    items: [
      { text: 'Command-line interface', link: '/cli' },
      { text: 'Default workflows', link: '/reference/default-workflows' },
      { text: 'Default theme', link: '/reference/default-theme' },
      { text: 'Default menu entries', link: '/reference/default-menu' },
    ],
  },
]

export default defineConfig({
  lang: 'en-US',
  title: 'Glyphlow',
  titleTemplate: ':title · Glyphlow',
  description:
    'A keyboard-first layer for macOS. Select text, press buttons, and run customizable TOML workflows without reaching for the mouse.',
  base,
  appearance: false,
  cleanUrls: true,
  lastUpdated: false,
  markdown: {
    theme: 'tokyo-night',
  },
  sitemap: {
    hostname: `${siteUrl}/`,
  },
  head: [
    ['link', { rel: 'icon', type: 'image/svg+xml', href: `${base}icon.svg` }],
    ['meta', { name: 'theme-color', content: '#091124' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'Glyphlow' }],
    ['meta', { property: 'og:title', content: 'Glyphlow — keyboard-first actions for macOS' }],
    [
      'meta',
      {
        property: 'og:description',
        content: 'Select text in any app. Act on it without the mouse.',
      },
    ],
    ['meta', { property: 'og:image', content: `${siteUrl}/og.png` }],
    ['meta', { property: 'og:image:width', content: '1280' }],
    ['meta', { property: 'og:image:height', content: '640' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: `${siteUrl}/og.png` }],
  ],
  themeConfig: {
    logo: '/icon.svg',
    siteTitle: 'Glyphlow',
    nav: [
      { text: 'Guide', link: '/guide/', activeMatch: '/guide/' },
      { text: 'Configuration', link: '/configuration/', activeMatch: '/configuration/' },
      { text: 'Workflows', link: '/workflows/', activeMatch: '/workflows/' },
      { text: 'CLI', link: '/cli', activeMatch: '/cli' },
      { text: "What's new", link: '/whats-new', activeMatch: '^/whats-new' },
    ],
    sidebar: {
      '/guide/': [
        {
          text: 'Guide',
          items: [
            { text: 'Introduction', link: '/guide/' },
            { text: 'Getting started', link: '/guide/getting-started' },
            { text: 'Using Glyphlow', link: '/guide/using-glyphlow' },
            { text: 'Files & live reload', link: '/guide/files-and-lifecycle' },
            { text: 'Troubleshooting', link: '/guide/troubleshooting' },
          ],
        },
      ],
      '/configuration/': [
        {
          text: 'Configuration',
          items: [
            { text: 'Overview', link: '/configuration/' },
            { text: 'General options', link: '/configuration/general' },
            { text: 'Theme', link: '/configuration/theme' },
            { text: 'Keys & hint labels', link: '/configuration/keys' },
            { text: 'Grid', link: '/configuration/grid' },
            { text: 'Text actions & editor', link: '/configuration/text-actions' },
            { text: 'Per-app overrides', link: '/configuration/app-overrides' },
          ],
        },
      ],
      '/workflows/': [
        {
          text: 'Workflows',
          items: [
            { text: 'Overview', link: '/workflows/' },
            { text: 'Anatomy of a workflow', link: '/workflows/anatomy' },
            { text: 'Starting roles', link: '/workflows/starting-roles' },
            { text: 'Action reference', link: '/workflows/actions' },
            { text: 'Action combos', link: '/workflows/combos' },
            { text: 'Finding targets', link: '/workflows/custom-targets' },
            { text: 'Execution & flow', link: '/workflows/execution' },
            { text: 'Cookbook', link: '/workflows/examples' },
            { text: 'Debugging', link: '/workflows/debugging' },
          ],
        },
        ...referenceSidebar,
      ],
      '/reference/': referenceSidebar,
      '/cli': referenceSidebar,
      '/whats-new': [
        {
          text: "What's new",
          items: [
            { text: 'v0.6.1', link: '/whats-new#v0-6-1' },
            { text: 'v0.6.0', link: '/whats-new#v0-6-0' },
            { text: 'v0.5.6', link: '/whats-new#v0-5-6' },
            { text: 'v0.5.5', link: '/whats-new#v0-5-5' },
          ],
        },
      ],
    },
    search: {
      provider: 'local',
      options: {
        detailedView: true,
        translations: {
          button: {
            buttonText: 'Search docs',
            buttonAriaLabel: 'Search docs',
          },
          modal: {
            displayDetails: 'Display detailed list',
            resetButtonTitle: 'Reset search',
            backButtonTitle: 'Close search',
            noResultsText: 'No results for',
            footer: {
              selectText: 'to select',
              selectKeyAriaLabel: 'enter',
              navigateText: 'to navigate',
              navigateUpKeyAriaLabel: 'up arrow',
              navigateDownKeyAriaLabel: 'down arrow',
              closeText: 'to close',
              closeKeyAriaLabel: 'escape',
            },
          },
        },
      },
    },
    outline: {
      level: [2, 3],
      label: 'On this page',
    },
    docFooter: {
      prev: 'Previous page',
      next: 'Next page',
    },
    socialLinks: [{ icon: 'github', link: 'https://github.com/blindFS/Glyphlow' }],
    notFound: {
      title: 'Page not found',
      quote: 'That hint did not match anything. Try another route.',
      linkLabel: 'Back to the docs',
      linkText: 'Go to the guide',
    },
    footer: {
      message: 'Released under the MIT License.',
      copyright: 'Copyright © 2026 zc he',
    },
  },
})
