# Glyphlow website

Source for the Glyphlow documentation and landing page. Built with
[VitePress](https://vitepress.dev). This branch (`website`) is an orphan branch:
it holds only the site and shares no history with `main`.

## Development

Requires Node.js 18+ (developed on Node 22).

```bash
npm install
npm run dev       # local dev server with hot reload
npm run build     # production build into docs/.vitepress/dist
npm run preview   # serve the production build locally
```

## Structure

```text
docs/
  .vitepress/
    config.mts          # site config: nav, sidebars, search, head/OG tags
    theme/
      index.ts          # extends the default theme with Layout.vue + custom.css
      Layout.vue        # uses Landing.vue for `layout: landing`, default otherwise
      Landing.vue       # custom landing page (single-file Vue component)
      custom.css        # dark Tokyo Night-style overrides for the docs layout
  index.md              # landing page (frontmatter layout: landing)
  guide/                # introduction, install, usage, files, troubleshooting
  configuration/        # config reference: general, theme, keys, grid, text actions, apps
  workflows/            # workflow reference: anatomy, roles, actions, targets, flow, cookbook, debugging
  reference/            # default workflows and default theme
  cli.md                # glyphlow-cli reference
  public/               # static assets: icon, og.png, recordings (screenshots/GIFs)
```

## Editing content

- Pages are Markdown with YAML frontmatter (`title`, `description`). Quote any
  frontmatter value that contains `: `.
- Sidebars and navigation live in `docs/.vitepress/config.mts`. Every link in a
  sidebar must point to an existing page or the build fails.
- The docs pages use the default VitePress theme; visual overrides belong in
  `docs/.vitepress/theme/custom.css` (CSS variables under `:root`, layout
  selectors below). Avoid hardcoding colors that clash with the palette in
  `src/config/theme.rs` of the main repository.
- The landing page is plain Vue + scoped CSS in `Landing.vue`; its `--gl-*`
  variables hold the palette derived from `assets/social-preview.html`.
- The documentation must match the source of truth in the main repository
  (`src/config/`, `src/app_engine/`, `src/bin/`). When behaviour changes there,
  update the matching page and the reference pages.

## Deployment

`.github/workflows/deploy.yml` builds the site on every push to `website` and
deploys it to GitHub Pages. The build takes two environment variables:

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `SITE_BASE` | `/` | Base path, e.g. `/Glyphlow/` for a project Pages site |
| `SITE_URL` | `https://blindfs.github.io/Glyphlow` | Absolute site URL used for canonical/sitemap/OG tags |

For a custom domain or another host, set `SITE_BASE=/` and `SITE_URL` to the
domain, and build with:

```bash
SITE_BASE=/ SITE_URL=https://example.com npm run build
```

In the repository's GitHub settings, set **Pages → Source** to
**GitHub Actions**, and make sure the `website` branch is listed under the
`github-pages` environment's deployment branches (**Settings → Environments →
github-pages → Deployment branches and tags**); by default only the default
branch is allowed and the deploy job fails.

The workflow takes `SITE_URL` from an optional repository variable of the same
name (**Settings → Secrets and variables → Actions → Variables**), falling back
to `https://<owner>.github.io/<repo>`. It is set to
`https://www.farseer.fun/Glyphlow` for this repository because the account's
Pages custom domain applies to project sites, and `blindfs.github.io/Glyphlow`
redirects there.

## License

MIT, same as Glyphlow.
