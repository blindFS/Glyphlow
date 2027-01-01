<script setup lang="ts">
import { ref } from 'vue'
import { withBase } from 'vitepress'

const menuOpen = ref(false)
const copiedInstall = ref(false)
const copiedCode = ref(false)

const installCommand = 'brew install blindfs/tools/glyphlow'

const workflowSnippet = `[[workflows]]
display = "Rewrite"
key = "R"
starting_role = "TextField"

actions = [
  "Focus",
  "Select",
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]

[[workflows]]
display = "99 Hint Press"
key = "9"
starting_role = "Window"

actions = [{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }]`

const navLinks = [
  { label: 'Features', href: '#features' },
  { label: 'Workflows', href: '#workflows' },
  { label: 'Customize', href: '#customize' },
  { label: "What's new", href: '/whats-new' },
  { label: 'Docs', href: '/guide/getting-started' },
  { label: 'GitHub', href: 'https://github.com/blindFS/Glyphlow', external: true },
]

const recipes = [
  {
    name: 'Rewrite',
    role: 'TextField',
    steps: ['Focus', 'Select', 'ShowMenu', 'WaitFor', 'Press'],
  },
  {
    name: 'Grid Click',
    role: 'Window',
    steps: ['GridMove', 'Click'],
  },
  {
    name: '99 Hint Press',
    role: 'Window',
    steps: ['Repeat 99', 'Activate Clickable', 'Sleep 1000'],
  },
]

function href(target: string) {
  return target.startsWith('http') || target.startsWith('#') ? target : withBase(target)
}

function asset(path: string) {
  return withBase(path)
}

function closeMenu() {
  menuOpen.value = false
}

async function copy(text: string, flag: typeof copiedInstall) {
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    const area = document.createElement('textarea')
    area.value = text
    area.style.position = 'fixed'
    area.style.opacity = '0'
    document.body.appendChild(area)
    area.select()
    document.execCommand('copy')
    area.remove()
  }
  flag.value = true
  window.setTimeout(() => {
    flag.value = false
  }, 1800)
}
</script>

<template>
  <div class="gl-landing">
    <header class="gl-nav">
      <div class="gl-container gl-nav-inner">
        <a class="gl-brand" :href="withBase('/')" aria-label="Glyphlow home" @click="closeMenu">
          <span class="gl-brand-tile">
            <img :src="asset('/icon.svg')" alt="" width="26" height="26" />
          </span>
          <span class="gl-brand-name">Glyphlow</span>
        </a>

        <nav class="gl-nav-links" aria-label="Primary">
          <a
            v-for="link in navLinks"
            :key="link.label"
            :href="href(link.href)"
            :target="link.external ? '_blank' : undefined"
            :rel="link.external ? 'noreferrer' : undefined"
          >
            {{ link.label }}
            <svg
              v-if="link.external"
              width="12"
              height="12"
              viewBox="0 0 12 12"
              fill="none"
              aria-hidden="true"
            >
              <path
                d="M4.5 2H10v5.5M10 2 5 7M9 7.5V9.5H2.5V3H4.5"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </a>
        </nav>

        <div class="gl-nav-actions">
          <a class="gl-btn gl-btn-primary gl-btn-sm" :href="withBase('/guide/getting-started')">
            Get started
          </a>
          <button
            class="gl-menu-btn"
            type="button"
            :aria-expanded="menuOpen"
            aria-label="Toggle navigation"
            @click="menuOpen = !menuOpen"
          >
            <svg v-if="!menuOpen" width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
              <path d="M3 5.5h14M3 10h14M3 14.5h14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
            </svg>
            <svg v-else width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
              <path d="m4.5 4.5 11 11m0-11-11 11" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
            </svg>
          </button>
        </div>
      </div>

      <div v-if="menuOpen" class="gl-mobile-menu">
        <a
          v-for="link in navLinks"
          :key="link.label"
          :href="href(link.href)"
          :target="link.external ? '_blank' : undefined"
          :rel="link.external ? 'noreferrer' : undefined"
          @click="closeMenu"
        >
          {{ link.label }}
        </a>
      </div>
    </header>

    <main>
      <section class="gl-hero">
        <div class="gl-hero-bg" aria-hidden="true">
          <div class="gl-hero-glow gl-hero-glow-blue"></div>
          <div class="gl-hero-glow gl-hero-glow-peri"></div>
          <div class="gl-hero-grid-lines"></div>
          <div class="gl-hero-vignette"></div>
        </div>

        <div class="gl-container gl-hero-grid">
          <div class="gl-hero-copy">
            <div class="gl-eyebrow">
              <span class="gl-pulse-dot"></span>
              macOS · v0.6.1 · MIT
            </div>

            <h1>
              Select text in any app.
              <span class="gl-h1-accent">Act on it without<br />the mouse.</span>
            </h1>

            <p class="gl-lede">
              Glyphlow is a keyboard-first action layer for macOS. Pick text, buttons,
              images, and menus with hint keys, then run built-in tools or your own TOML
              workflows — without reaching for the trackpad.
            </p>

            <div class="gl-cta-row">
              <a class="gl-btn gl-btn-primary gl-btn-lg" :href="withBase('/guide/getting-started')">
                Get started
                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                  <path d="M3 8h10m-4-4 4 4-4 4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </a>
              <a class="gl-btn gl-btn-ghost gl-btn-lg" :href="withBase('/workflows/')">
                Explore workflows
              </a>
            </div>

            <button
              class="gl-install"
              type="button"
              :aria-label="`Copy install command: ${installCommand}`"
              @click="copy(installCommand, copiedInstall)"
            >
              <span class="gl-install-prompt">$</span>
              <code>{{ installCommand }}</code>
              <span class="gl-copy" :class="{ 'is-copied': copiedInstall }">
                {{ copiedInstall ? 'Copied' : 'Copy' }}
              </span>
            </button>

            <div class="gl-meta-row">
              <span><i class="gl-meta-dot"></i><b>customizable</b> keys, themes &amp; workflows</span>
              <span class="gl-meta-sep"></span>
              <span>Apple Accessibility + VisionKit OCR</span>
            </div>
          </div>

          <div class="gl-hero-art" aria-label="Glyphlow overlay examples">
            <div class="gl-art-halo" aria-hidden="true"></div>

            <div class="gl-art-tile" aria-hidden="true">
              <img :src="asset('/icon.svg')" alt="" width="68" height="68" />
            </div>

            <figure class="gl-shot gl-shot-a">
              <img
                :src="asset('/recordings/menu.png')"
                alt="Glyphlow target menu with keyed actions"
                width="440"
                height="772"
              />
            </figure>

            <figure class="gl-shot gl-shot-b">
              <img
                :src="asset('/recordings/hints.png')"
                alt="Hint labels placed over a settings sidebar"
                width="574"
                height="1092"
              />
            </figure>

            <div class="gl-chip gl-chip-a" aria-hidden="true">PR</div>
            <div class="gl-chip gl-chip-b" aria-hidden="true">XA</div>

            <div class="gl-trigger-pill" aria-hidden="true">
              <span class="gl-keycap">⌥</span>
              <span class="gl-keycap">G</span>
              <span>open dashboard</span>
            </div>
          </div>
        </div>

        <div class="gl-hero-strip">
          <div class="gl-container gl-strip-grid">
            <div>
              <strong>⌥ G</strong>
              <span>default global trigger</span>
            </div>
            <div>
              <strong>26 actions</strong>
              <span>to compose workflows from</span>
            </div>
            <div>
              <strong>TOML + hot reload</strong>
              <span>one file, applied live</span>
            </div>
            <div>
              <strong>100% local</strong>
              <span>open source, no cloud</span>
            </div>
          </div>
        </div>
      </section>

      <section id="features" class="gl-section">
        <div class="gl-container">
          <div class="gl-section-head">
            <div class="gl-kicker">The mouse-free layer</div>
            <h2>Everything you need to stay on the keyboard.</h2>
            <p class="gl-section-lede">
              Glyphlow reads the macOS accessibility tree and Apple VisionKit OCR, then
              puts keys on whatever you can see. Pick a target, run an action, keep typing.
            </p>
          </div>

          <div class="gl-bento">
            <article class="gl-card gl-card-7">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M4 5.5h12M4 10h7M4 14.5h9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
                    <rect x="13" y="8" width="4" height="4" rx="1" stroke="currentColor" stroke-width="1.4" />
                  </svg>
                </div>
                <h3>Pick text, buttons, and everything between.</h3>
                <p>
                  Hints are laid over real UI elements, so you can grab static text, buttons,
                  images, scrollbars — even text inside a game or canvas that a mouse cannot
                  select. VisionKit OCR covers the pixels the accessibility tree misses.
                </p>
                <div class="gl-tags">
                  <span>Accessibility tree</span>
                  <span>VisionKit OCR</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-cuno">
                <img
                  :src="asset('/recordings/cuno.gif')"
                  alt="Picking text inside a video game with Glyphlow hints"
                  width="600"
                  height="271"
                  loading="lazy"
                />
              </div>
            </article>

            <article class="gl-card gl-card-5">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M4 5h12M4 10h12M4 15h7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
                    <path d="M13.5 13v4m0 0 1.8-1.8M13.5 17l1.8 1.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
                  </svg>
                </div>
                <h3>Select a paragraph with two picks.</h3>
                <p>
                  Tap <kbd>Shift</kbd> to anchor a range, pick both ends, and Glyphlow
                  assembles the text between them. Perfect for lyrics, logs, and long passages.
                </p>
                <div class="gl-tags">
                  <span>Multi-selection</span>
                  <span>Shift</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-multi">
                <img
                  :src="asset('/recordings/multi-selection.gif')"
                  alt="Selecting lyrics across Apple Music with multi-selection"
                  width="600"
                  height="398"
                  loading="lazy"
                />
              </div>
            </article>

            <article class="gl-card gl-card-5">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M5 4.5h5l2 2h3v9H5z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" />
                    <path d="M8 10.5h4M8 13h3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
                  </svg>
                </div>
                <h3>Workflows from primitive actions.</h3>
                <p>
                  Chain <code>Focus</code>, <code>Select</code>, <code>ShowMenu</code>,
                  <code>WaitFor</code>, <code>Press</code>, <code>OpenApp</code>, and more.
                  Trigger them from the dashboard, a text or image menu, or the CLI.
                </p>
                <div class="gl-chain" aria-label="Example workflow steps">
                  <span>Focus</span><i>→</i><span>Select</span><i>→</i><span>ShowMenu</span><i>→</i><span>WaitFor</span><i>→</i><span>Press</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-workflow">
                <img
                  :src="asset('/recordings/workflow.gif')"
                  alt="A Glyphlow workflow acting on a block of text"
                  width="600"
                  height="142"
                  loading="lazy"
                />
              </div>
            </article>

            <article class="gl-card gl-card-7">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M11 3 5 11h4l-1 6 6-8h-4z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" />
                  </svg>
                </div>
                <h3>Edit in your editor. Save to sync back.</h3>
                <p>
                  Send selected text or an input field to Zed, Neovim, VS Code, or any command.
                  Glyphlow watches a temporary file and writes every save straight back into
                  the app — including fields that are awkward to edit inline.
                </p>
                <div class="gl-tags">
                  <span>Live writeback</span>
                  <span>{glyphlow_temp_file}</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-editor">
                <img
                  :src="asset('/recordings/prompt.gif')"
                  alt="Editing a selected block of text in an external editor"
                  width="600"
                  height="519"
                  loading="lazy"
                />
              </div>
            </article>

            <article class="gl-card gl-card-5">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M4 5.5h12M4 10h8M4 14.5h10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
                    <path d="M14 8.5v4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
                  </svg>
                </div>
                <h3>Narrow a long selection word by word.</h3>
                <p>
                  Split a picked passage into word-sized hints, then multi-select both ends to
                  isolate exactly the phrase you need. No careful dragging required.
                </p>
                <div class="gl-tags">
                  <span>Word picker</span>
                  <span>Precise selection</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-wordpicker">
                <img
                  :src="asset('/recordings/word-picker.png')"
                  alt="Glyphlow word picker placing hints over individual words"
                  width="880"
                  height="774"
                  loading="lazy"
                />
              </div>
            </article>

            <article class="gl-card gl-card-7">
              <div class="gl-card-copy">
                <div class="gl-card-icon" aria-hidden="true">
                  <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M4 5.5c2-1.4 4-1.4 6 0v9c-2-1.4-4-1.4-6 0zM16 5.5c-2-1.4-4-1.4-6 0v9c2-1.4 4-1.4 6 0z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />
                  </svg>
                </div>
                <h3>Look words up without leaving the app.</h3>
                <p>
                  Apple Dictionary opens in a styled pop-up that respects dictionary CSS. Scroll
                  with <kbd>J</kbd> / <kbd>K</kbd>, adjust distance, and get straight back to
                  what you were doing.
                </p>
                <div class="gl-tags">
                  <span>Apple Dictionary</span>
                  <span>J / K scroll</span>
                </div>
              </div>
              <div class="gl-card-media gl-media-dict">
                <img
                  :src="asset('/recordings/dict-view.png')"
                  alt="Glyphlow dictionary pop-up showing an English-Chinese definition"
                  width="742"
                  height="634"
                  loading="lazy"
                />
              </div>
            </article>
          </div>
        </div>
      </section>

      <section id="lean" class="gl-lean">
        <div class="gl-container">
          <div class="gl-lean-head">
            <div class="gl-kicker">Small on purpose</div>
            <p>
              One native binary with no plugin runtime — and nothing reads your screen until
              you ask.
            </p>
          </div>
          <div class="gl-lean-grid">
            <div>
              <strong>Lightweight</strong>
              <span>One binary, three files on disk, no runtime or helper daemons</span>
            </div>
            <div>
              <strong>Responsive</strong>
              <span>Native overlay, on-demand tree reads, live config reload</span>
            </div>
            <div>
              <strong>Memory-lean</strong>
              <span>No embedded browser, no per-app agents, released after each use</span>
            </div>
            <div>
              <strong>Plugin-free</strong>
              <span>Text actions are shell commands, workflows are plain TOML</span>
            </div>
          </div>
        </div>
      </section>

      <section id="workflows" class="gl-section gl-section-alt">
        <div class="gl-container">
          <div class="gl-workflow-grid">
            <div class="gl-workflow-copy">
              <div class="gl-kicker">Workflows</div>
              <h2>Automate the clicks you keep repeating.</h2>
              <p class="gl-section-lede">
                A workflow is a named key sequence and an ordered list of primitive actions.
                Gate it by the kind of element selected, limit it to specific apps, and let
                Glyphlow wait for a menu or let you pick a target mid-run.
              </p>

              <ul class="gl-check-list">
                <li>Trigger from the dashboard, a text or image menu, or <code>glyphlow-cli</code></li>
                <li>Gate by accessibility role and focused app bundle id</li>
                <li>Wait for menus, search for controls, pick with hints</li>
                <li>Repeat loops, hold keys, drag with the grid, open apps and URLs</li>
              </ul>

              <div class="gl-recipes">
                <div v-for="recipe in recipes" :key="recipe.name" class="gl-recipe">
                  <div class="gl-recipe-head">
                    <strong>{{ recipe.name }}</strong>
                    <span>{{ recipe.role }}</span>
                  </div>
                  <div class="gl-recipe-steps">
                    <template v-for="(step, index) in recipe.steps" :key="step">
                      <span>{{ step }}</span>
                      <i v-if="index < recipe.steps.length - 1">→</i>
                    </template>
                  </div>
                </div>
              </div>

              <a class="gl-text-link" :href="withBase('/workflows/')">
                Read the workflow guide
                <svg width="15" height="15" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                  <path d="M3 8h10m-4-4 4 4-4 4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </a>
            </div>

            <div class="gl-code-card">
              <div class="gl-code-head">
                <div class="gl-traffic" aria-hidden="true"><i></i><i></i><i></i></div>
                <span class="gl-code-file">config.toml</span>
                <button
                  class="gl-code-copy"
                  type="button"
                  :aria-label="`Copy workflow example`"
                  @click="copy(workflowSnippet, copiedCode)"
                >
                  {{ copiedCode ? 'Copied' : 'Copy' }}
                </button>
              </div>
              <pre class="gl-code"><code><span class="tok-table">[[workflows]]</span>
<span class="tok-key">display</span> = <span class="tok-str">"Rewrite"</span>
<span class="tok-key">key</span> = <span class="tok-str">"R"</span>
<span class="tok-key">starting_role</span> = <span class="tok-str">"TextField"</span>

<span class="tok-key">actions</span> = [
  <span class="tok-str">"Focus"</span>,
  <span class="tok-str">"Select"</span>,
  <span class="tok-str">"ShowMenu"</span>,
  { <span class="tok-fn">WaitFor</span> = [{ <span class="tok-key">role</span> = <span class="tok-str">"MenuItem"</span>, <span class="tok-key">title</span> = <span class="tok-str">"Rewrite"</span> }, <span class="tok-num">1000</span>] },
  <span class="tok-str">"Press"</span>,
]

<span class="tok-table">[[workflows]]</span>
<span class="tok-key">display</span> = <span class="tok-str">"99 Hint Press"</span>
<span class="tok-key">key</span> = <span class="tok-str">"9"</span>
<span class="tok-key">starting_role</span> = <span class="tok-str">"Window"</span>

<span class="tok-key">actions</span> = [{ <span class="tok-fn">Repeat</span> = [<span class="tok-num">99</span>, [{ <span class="tok-fn">Activate</span> = <span class="tok-str">"Clickable"</span> }, { <span class="tok-fn">Sleep</span> = <span class="tok-num">1000</span> }]] }]</code></pre>
              <div class="gl-code-foot">
                <span>One file.</span>
                <span>Live reload.</span>
                <span>No plugins.</span>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section id="customize" class="gl-section">
        <div class="gl-container">
          <div class="gl-section-head">
            <div class="gl-kicker">Make it yours</div>
            <h2>One TOML file controls the whole layer.</h2>
            <p class="gl-section-lede">
              Tune colors, fonts, hint alphabets, menus, scrolling, OCR languages, and
              per-app behavior. Changes reload while Glyphlow is running.
            </p>
          </div>

          <div class="gl-custom-grid">
            <article class="gl-custom-card">
              <div class="gl-custom-head">
                <h3>Theme</h3>
                <span>Tokyo Night by default</span>
              </div>
              <p>
                Colors for hints, menus, frames, shadows, and dictionary highlights. Fonts use
                any installed macOS font and point size.
              </p>
              <div class="gl-swatches" aria-label="Default theme colors">
                <i style="--swatch: #769ff0" title="Hint background"></i>
                <i style="--swatch: #111726" title="Menu background"></i>
                <i style="--swatch: #9ece6a" title="Selected text"></i>
                <i style="--swatch: #e0af68" title="Headers"></i>
                <i style="--swatch: #f7768e" title="Errors"></i>
                <i style="--swatch: #bb9af7" title="Frame accent"></i>
              </div>
              <div class="gl-theme-demo" aria-hidden="true">
                <span class="gl-demo-hint">AB</span>
                <div class="gl-demo-menu">
                  <b>Pick an Action for Text:</b>
                  <span><em>(C)</em> Copy</span>
                  <span><em>(D)</em> Dictionary</span>
                  <span><em>(S)</em> Split</span>
                </div>
              </div>
            </article>

            <article class="gl-custom-card">
              <div class="gl-custom-head">
                <h3>Keys &amp; hint labels</h3>
                <span>Home row or full alphabet</span>
              </div>
              <p>
                Use all 26 letters or a compact home-row alphabet. Built-in menu keys
                and labels are remappable, chords are supported, and the global trigger
                is fully rebindable.
              </p>
              <div class="gl-keycaps" aria-label="Home row hint keys">
                <span v-for="key in ['A', 'S', 'D', 'F', 'J', 'K', 'L', ';']" :key="key">{{ key }}</span>
              </div>
              <div class="gl-snippet">
                <code>hint_keys = "asdfjkl;"</code>
                <code>[global_trigger_key]</code>
                <code>keys = "ALT + G"</code>
              </div>
            </article>

            <article class="gl-custom-card">
              <div class="gl-custom-head">
                <h3>Per-app overrides</h3>
                <span>Different rules for different apps</span>
              </div>
              <p>
                Override visibility checking, scroll distance, element thresholds, and covered
                element handling for any bundle id. Values revert when you switch away.
              </p>
              <div class="gl-snippet">
                <code>[apps."com.apple.Safari"]</code>
                <code>visibility_checking_level = "Strict"</code>
                <code>scroll_distance = 0.1</code>
              </div>
            </article>

            <article class="gl-custom-card">
              <div class="gl-custom-head">
                <h3>Text actions &amp; editor</h3>
                <span>Your commands, your tools</span>
              </div>
              <p>
                Add keyed commands to the text menu with <code>{glyphlow_text}</code> injected
                into arguments. Pipe output back into the selection or open any editor.
              </p>
              <div class="gl-snippet">
                <code>command = "open"</code>
                <code>args = ["-a", "Zed", "{glyphlow_temp_file}"]</code>
                <code>args = ["-c", "…{glyphlow_text}…"]</code>
              </div>
            </article>
          </div>

          <div class="gl-cli-strip">
            <div class="gl-cli-copy">
              <div class="gl-kicker">Command-line interface</div>
              <h3>Drive Glyphlow from anywhere.</h3>
              <p>
                The optional <code>glyphlow-cli</code> talks to the running server over a Unix
                socket, so Raycast scripts, shell aliases, and keyboard remappers can trigger
                picks and workflows.
              </p>
              <a class="gl-text-link" :href="withBase('/cli')">
                CLI reference
                <svg width="15" height="15" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                  <path d="M3 8h10m-4-4 4 4-4 4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </a>
            </div>
            <div class="gl-terminal" aria-label="Example CLI session">
              <div class="gl-terminal-bar">
                <span>glyphlow-cli</span>
                <span class="gl-term-dots" aria-hidden="true"><i></i><i></i><i></i></span>
              </div>
              <pre><code><span class="tok-prompt">$</span> glyphlow-cli workflow list
<span class="tok-out">| NAME          | KEY | ROLE      | APPS | STEPS |</span>
<span class="tok-out">| ProofRead     | PR  | TextField | any  | 5     |</span>
<span class="tok-out">| Grid Click    | G   | Window    | any  | 2     |</span>

<span class="tok-prompt">$</span> glyphlow-cli workflow run proofread
<span class="tok-out">Requested workflow matching `proofread`.</span>

<span class="tok-prompt">$</span> glyphlow-cli activate clickable
<span class="tok-out">Requested activation of clickable elements.</span></code></pre>
            </div>
          </div>
        </div>
      </section>

      <section class="gl-cta-section">
        <div class="gl-container">
          <div class="gl-cta-panel">
            <div class="gl-cta-bg" aria-hidden="true">
              <div class="gl-hero-grid-lines"></div>
            </div>
            <div class="gl-cta-tile">
              <img :src="asset('/icon.svg')" alt="" width="56" height="56" />
            </div>
            <h2>Stop reaching for the mouse.</h2>
            <p>
              Install Glyphlow, grant Accessibility access, and press <kbd>⌥</kbd> <kbd>G</kbd>.
              Your next action is one hint away.
            </p>
            <div class="gl-cta-row">
              <a class="gl-btn gl-btn-primary gl-btn-lg" :href="withBase('/guide/getting-started')">
                Get started
                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                  <path d="M3 8h10m-4-4 4 4-4 4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </a>
              <a class="gl-btn gl-btn-ghost gl-btn-lg" :href="withBase('/workflows/')">
                Browse workflow recipes
              </a>
            </div>
            <button
              class="gl-install gl-install-center"
              type="button"
              :aria-label="`Copy install command: ${installCommand}`"
              @click="copy(installCommand, copiedInstall)"
            >
              <span class="gl-install-prompt">$</span>
              <code>{{ installCommand }}</code>
              <span class="gl-copy" :class="{ 'is-copied': copiedInstall }">
                {{ copiedInstall ? 'Copied' : 'Copy' }}
              </span>
            </button>
          </div>
        </div>
      </section>
    </main>

    <footer class="gl-footer">
      <div class="gl-container gl-footer-inner">
        <div class="gl-footer-brand">
          <a class="gl-brand" :href="withBase('/')">
            <span class="gl-brand-tile">
              <img :src="asset('/icon.svg')" alt="" width="24" height="24" />
            </span>
            <span class="gl-brand-name">Glyphlow</span>
          </a>
          <p>Keyboard-first actions for most apps on macOS. Open source under the MIT license.</p>
        </div>
        <div class="gl-footer-links">
          <div>
            <span>Docs</span>
            <a :href="withBase('/guide/')">Guide</a>
            <a :href="withBase('/configuration/')">Configuration</a>
            <a :href="withBase('/workflows/')">Workflows</a>
            <a :href="withBase('/cli')">CLI</a>
          </div>
          <div>
            <span>Project</span>
            <a href="https://github.com/blindFS/Glyphlow" target="_blank" rel="noreferrer">GitHub</a>
            <a href="https://github.com/blindFS/Glyphlow/releases" target="_blank" rel="noreferrer">Releases</a>
            <a href="https://github.com/blindFS/Glyphlow/blob/main/LICENSE" target="_blank" rel="noreferrer">License</a>
          </div>
        </div>
      </div>
      <div class="gl-container gl-footer-bottom">
        <span>© 2026 zc he · MIT License</span>
        <span>Made for macOS.</span>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.gl-landing {
  --gl-bg: #091124;
  --gl-bg-2: #0c1a36;
  --gl-bg-3: #0a1526;
  --gl-surface: #0d1a2e;
  --gl-surface-2: #101f3a;
  --gl-blue: #2cb3ed;
  --gl-blue-soft: #55c6f4;
  --gl-peri: #769ff0;
  --gl-text: #f3f7ff;
  --gl-text-2: #a2afcb;
  --gl-text-3: #8593b2;
  --gl-border: rgba(118, 159, 240, 0.14);
  --gl-border-strong: rgba(196, 208, 235, 0.32);
  --gl-mono: "SF Mono", "Andale Mono", Menlo, Consolas, monospace;
  --gl-sans: -apple-system, BlinkMacSystemFont, "SF Pro Display", "SF Pro Text", "Helvetica Neue", sans-serif;
  --gl-max: 1180px;
  min-height: 100vh;
  background: var(--gl-bg);
  color: var(--gl-text-2);
  font-family: var(--gl-sans);
  -webkit-font-smoothing: antialiased;
  overflow-x: clip;
}

.gl-landing *,
.gl-landing *::before,
.gl-landing *::after {
  box-sizing: border-box;
}

.gl-landing a {
  color: inherit;
  text-decoration: none;
}

.gl-landing img {
  max-width: 100%;
}

.gl-container {
  width: min(calc(100% - 48px), var(--gl-max));
  margin: 0 auto;
}

/* ---------- buttons ---------- */
.gl-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border-radius: 12px;
  border: 1px solid transparent;
  font-family: var(--gl-sans);
  font-weight: 600;
  font-size: 14px;
  line-height: 1;
  padding: 0 16px;
  height: 40px;
  cursor: pointer;
  transition: transform 0.2s ease, background 0.2s ease, border-color 0.2s ease, box-shadow 0.2s ease;
  white-space: nowrap;
}

.gl-btn-sm {
  height: 36px;
  padding: 0 14px;
  font-size: 13px;
  border-radius: 10px;
}

.gl-btn-lg {
  height: 48px;
  padding: 0 22px;
  font-size: 15px;
}

.gl-btn-primary {
  background: linear-gradient(180deg, #55c6f4 0%, #2cb3ed 100%);
  color: #06101f !important;
  box-shadow: 0 10px 28px rgba(44, 179, 237, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.32);
}

.gl-btn-primary:hover {
  transform: translateY(-1px);
  box-shadow: 0 14px 34px rgba(44, 179, 237, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.38);
}

.gl-btn-ghost {
  background: rgba(13, 26, 46, 0.62);
  border-color: rgba(196, 208, 235, 0.22);
  color: #e8efff !important;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

.gl-btn-ghost:hover {
  transform: translateY(-1px);
  border-color: rgba(44, 179, 237, 0.5);
  background: rgba(16, 31, 58, 0.82);
}

.gl-text-link {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--gl-blue) !important;
  font-size: 14.5px;
  font-weight: 600;
  transition: gap 0.2s ease, color 0.2s ease;
}

.gl-text-link:hover {
  gap: 12px;
  color: var(--gl-blue-soft) !important;
}

/* ---------- nav ---------- */
.gl-nav {
  position: sticky;
  top: 0;
  z-index: 60;
  background: rgba(9, 17, 36, 0.78);
  border-bottom: 1px solid rgba(118, 159, 240, 0.1);
  backdrop-filter: blur(18px) saturate(140%);
  -webkit-backdrop-filter: blur(18px) saturate(140%);
}

.gl-nav-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  height: 68px;
}

.gl-brand {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  color: var(--gl-text) !important;
  flex: none;
}

.gl-brand-tile {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--gl-surface);
  border: 1px solid rgba(44, 179, 237, 0.3);
  box-shadow: 0 6px 16px rgba(0, 0, 0, 0.35), 0 0 18px rgba(44, 179, 237, 0.16);
}

.gl-brand-tile img {
  display: block;
  width: 24px;
  height: 24px;
}

.gl-brand-name {
  font-size: 18px;
  font-weight: 600;
  letter-spacing: -0.02em;
}

.gl-nav-links {
  display: flex;
  align-items: center;
  gap: 28px;
  margin-left: auto;
  margin-right: 10px;
}

.gl-nav-links a {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--gl-text-2);
  font-size: 14px;
  font-weight: 500;
  transition: color 0.2s ease;
}

.gl-nav-links a:hover {
  color: var(--gl-text);
}

.gl-nav-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
}

.gl-menu-btn {
  display: none;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border-radius: 10px;
  border: 1px solid rgba(118, 159, 240, 0.2);
  background: rgba(13, 26, 46, 0.6);
  color: var(--gl-text);
  cursor: pointer;
}

.gl-mobile-menu {
  display: none;
  flex-direction: column;
  gap: 2px;
  padding: 10px 24px 16px;
  border-top: 1px solid rgba(118, 159, 240, 0.1);
  background: rgba(9, 17, 36, 0.96);
}

.gl-mobile-menu a {
  padding: 11px 4px;
  font-size: 15px;
  color: var(--gl-text-2);
  border-bottom: 1px solid rgba(118, 159, 240, 0.08);
}

.gl-mobile-menu a:last-child {
  border-bottom: 0;
}

/* ---------- hero ---------- */
.gl-hero {
  position: relative;
  overflow: hidden;
  padding: 64px 0 0;
  isolation: isolate;
}

.gl-hero-bg {
  position: absolute;
  inset: 0;
  z-index: -1;
  background:
    radial-gradient(900px 640px at 88% -10%, rgba(44, 179, 237, 0.16), transparent 60%),
    linear-gradient(150deg, #091124 0%, #0c1a36 56%, #0a1526 100%);
}

.gl-hero-glow {
  position: absolute;
  inset: 0;
}

.gl-hero-glow-blue {
  background: radial-gradient(760px 680px at 72% 46%, rgba(44, 179, 237, 0.2), transparent 64%);
}

.gl-hero-glow-peri {
  background: radial-gradient(680px 560px at 2% 100%, rgba(118, 159, 240, 0.15), transparent 66%);
}

.gl-hero-grid-lines {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(118, 159, 240, 0.16) 1px, transparent 1px);
  background-size: 30px 30px;
  -webkit-mask-image: radial-gradient(940px 680px at 50% 44%, #000 16%, transparent 78%);
  mask-image: radial-gradient(940px 680px at 50% 44%, #000 16%, transparent 78%);
}

.gl-hero-vignette {
  position: absolute;
  inset: 0;
  background: radial-gradient(1120px 760px at 50% 46%, transparent 42%, rgba(4, 7, 14, 0.82) 100%);
}

.gl-hero-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.08fr) minmax(0, 0.92fr);
  align-items: center;
  gap: 44px;
  padding-top: 14px;
  padding-bottom: 58px;
}

.gl-eyebrow {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-radius: 999px;
  border: 1px solid rgba(44, 179, 237, 0.24);
  background: rgba(44, 179, 237, 0.08);
  color: #a9e2fb;
  font-family: var(--gl-mono);
  font-size: 11.5px;
  letter-spacing: 0.07em;
  text-transform: uppercase;
}

.gl-pulse-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--gl-blue);
  box-shadow: 0 0 10px rgba(44, 179, 237, 0.95);
}

.gl-hero h1 {
  margin: 24px 0 0;
  color: var(--gl-text);
  font-size: clamp(2.55rem, 4.6vw, 3.8rem);
  font-weight: 600;
  line-height: 0.99;
  letter-spacing: -0.045em;
}

.gl-h1-accent {
  display: block;
  margin-top: 6px;
  background: linear-gradient(98deg, #f3f7ff 0%, #c1d9ff 42%, #55c6f4 100%);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}

.gl-lede {
  max-width: 560px;
  margin: 24px 0 0;
  color: var(--gl-text-2);
  font-size: 17px;
  line-height: 1.65;
  letter-spacing: -0.005em;
}

.gl-cta-row {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 30px;
}

.gl-install {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  max-width: 100%;
  margin-top: 18px;
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px solid rgba(118, 159, 240, 0.18);
  background: rgba(11, 22, 43, 0.86);
  color: #c7d3ea;
  font-family: var(--gl-mono);
  font-size: 12.5px;
  line-height: 1.4;
  cursor: pointer;
  transition: border-color 0.2s ease, background 0.2s ease;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04);
  text-align: left;
}

.gl-install:hover {
  border-color: rgba(44, 179, 237, 0.4);
  background: rgba(13, 26, 46, 0.95);
}

.gl-install-prompt {
  color: var(--gl-blue);
  font-weight: 700;
  flex: none;
}

.gl-install code {
  min-width: 0;
  overflow-x: auto;
  white-space: nowrap;
  scrollbar-width: none;
  color: inherit;
  font-family: inherit;
  font-size: inherit;
  background: none;
  padding: 0;
}

.gl-install code::-webkit-scrollbar {
  display: none;
}

.gl-copy {
  flex: none;
  margin-left: 4px;
  padding: 4px 8px;
  border-radius: 7px;
  border: 1px solid rgba(118, 159, 240, 0.18);
  background: rgba(118, 159, 240, 0.08);
  color: var(--gl-text-2);
  font-size: 11px;
  letter-spacing: 0.02em;
  transition: color 0.2s ease, border-color 0.2s ease, background 0.2s ease;
}

.gl-install:hover .gl-copy {
  color: var(--gl-text);
  border-color: rgba(44, 179, 237, 0.35);
}

.gl-copy.is-copied {
  color: #9ece6a;
  border-color: rgba(158, 206, 106, 0.45);
  background: rgba(158, 206, 106, 0.1);
}

.gl-meta-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 14px;
  margin-top: 20px;
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 11.5px;
  letter-spacing: 0.015em;
}

.gl-meta-row b {
  color: var(--gl-blue);
  font-weight: 500;
}

.gl-meta-dot {
  display: inline-block;
  width: 5px;
  height: 5px;
  margin-right: 7px;
  border-radius: 50%;
  background: var(--gl-blue);
  box-shadow: 0 0 9px rgba(44, 179, 237, 0.9);
  vertical-align: 1px;
}

.gl-meta-sep {
  width: 1px;
  height: 12px;
  background: rgba(118, 159, 240, 0.25);
}

/* ---------- hero art ---------- */
.gl-hero-art {
  position: relative;
  height: 560px;
  min-width: 0;
}

.gl-art-halo {
  position: absolute;
  inset: 4% -4% 6% 2%;
  background: radial-gradient(closest-side, rgba(44, 179, 237, 0.25), transparent 72%);
  filter: blur(12px);
}

.gl-art-tile {
  position: absolute;
  left: 4px;
  top: 6px;
  z-index: 5;
  display: grid;
  place-items: center;
  width: 96px;
  height: 96px;
  border-radius: 26px;
  background: var(--gl-surface);
  border: 1px solid rgba(44, 179, 237, 0.3);
  box-shadow:
    0 26px 48px rgba(0, 0, 0, 0.52),
    0 0 52px rgba(44, 179, 237, 0.24),
    inset 0 2px 0 rgba(255, 255, 255, 0.07);
}

.gl-art-tile img {
  display: block;
  width: 66px;
  height: 66px;
}

.gl-shot {
  position: absolute;
  margin: 0;
  overflow: hidden;
  border-radius: 10px;
  background: var(--gl-surface);
  box-shadow:
    0 0 0 1px rgba(196, 208, 235, 0.46),
    0 34px 62px rgba(0, 0, 0, 0.64),
    0 0 46px rgba(44, 179, 237, 0.2);
  will-change: transform;
}

.gl-shot img {
  display: block;
  width: 100%;
  height: auto;
}

.gl-shot-a {
  left: 34px;
  top: 132px;
  z-index: 2;
  width: 216px;
  transform: rotate(-4deg);
  animation: gl-float-a 9s ease-in-out infinite;
}

.gl-shot-b {
  right: 2px;
  top: 42px;
  z-index: 3;
  width: 236px;
  transform: rotate(3.5deg);
  animation: gl-float-b 11s ease-in-out infinite;
}

@keyframes gl-float-a {
  0%,
  100% {
    transform: rotate(-4deg) translateY(0);
  }
  50% {
    transform: rotate(-4deg) translateY(-9px);
  }
}

@keyframes gl-float-b {
  0%,
  100% {
    transform: rotate(3.5deg) translateY(0);
  }
  50% {
    transform: rotate(3.5deg) translateY(-11px);
  }
}

.gl-chip {
  position: absolute;
  z-index: 6;
  padding: 6px 9px;
  border-radius: 7px;
  background: linear-gradient(180deg, #a9c4ff 0%, #769ff0 100%);
  color: #111726;
  font-family: var(--gl-mono);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.04em;
  line-height: 1;
  box-shadow: 0 8px 18px rgba(0, 0, 0, 0.48), 0 0 22px rgba(118, 159, 240, 0.42);
}

.gl-chip-a {
  left: 38%;
  top: 18%;
  transform: rotate(-3deg);
}

.gl-chip-b {
  right: 20%;
  bottom: 10%;
  transform: rotate(3deg);
  background: linear-gradient(180deg, #9ff0c2 0%, #6fd89a 100%);
  box-shadow: 0 8px 18px rgba(0, 0, 0, 0.48), 0 0 22px rgba(111, 216, 154, 0.4);
}

.gl-trigger-pill {
  position: absolute;
  left: 70px;
  bottom: 2px;
  z-index: 6;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px 8px 9px;
  border-radius: 999px;
  border: 1px solid rgba(196, 208, 235, 0.22);
  background: rgba(11, 22, 43, 0.9);
  color: var(--gl-text-2);
  font-family: var(--gl-mono);
  font-size: 11.5px;
  box-shadow: 0 14px 30px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(10px);
}

.gl-keycap {
  display: inline-grid;
  place-items: center;
  min-width: 24px;
  height: 24px;
  padding: 0 6px;
  border-radius: 6px;
  border: 1px solid rgba(196, 208, 235, 0.24);
  border-bottom-color: rgba(196, 208, 235, 0.4);
  background: linear-gradient(180deg, #1a2c4c 0%, #101e36 100%);
  color: var(--gl-text);
  font-family: var(--gl-mono);
  font-size: 12px;
  line-height: 1;
  box-shadow: 0 2px 0 rgba(0, 0, 0, 0.35);
}

.gl-hero-strip {
  position: relative;
  border-top: 1px solid rgba(118, 159, 240, 0.12);
  background: rgba(8, 15, 31, 0.42);
  backdrop-filter: blur(8px);
}

.gl-strip-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.gl-strip-grid > div {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 22px 24px;
  border-left: 1px solid rgba(118, 159, 240, 0.1);
}

.gl-strip-grid > div:first-child {
  border-left: 0;
  padding-left: 0;
}

.gl-strip-grid strong {
  color: var(--gl-text);
  font-size: 15px;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.gl-strip-grid span {
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 11px;
  letter-spacing: 0.02em;
}

.gl-lean {
  padding: 46px 0 50px;
  border-top: 1px solid rgba(118, 159, 240, 0.1);
  background: rgba(8, 15, 31, 0.42);
  scroll-margin-top: 72px;
}

.gl-lean-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px 22px;
  margin-bottom: 26px;
}

.gl-lean-head p {
  margin: 0;
  color: var(--gl-text-2);
  font-size: 15px;
}

.gl-lean-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.gl-lean-grid > div {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 4px 24px;
  border-left: 1px solid rgba(118, 159, 240, 0.1);
}

.gl-lean-grid > div:first-child {
  padding-left: 0;
  border-left: 0;
}

.gl-lean-grid strong {
  color: var(--gl-text);
  font-size: 15px;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.gl-lean-grid span {
  color: var(--gl-text-3);
  font-size: 13px;
  line-height: 1.5;
}

/* ---------- sections ---------- */
.gl-section {
  position: relative;
  padding: 108px 0;
  scroll-margin-top: 72px;
}

.gl-section-alt {
  border-top: 1px solid rgba(118, 159, 240, 0.1);
  border-bottom: 1px solid rgba(118, 159, 240, 0.1);
  background:
    radial-gradient(800px 480px at 88% 8%, rgba(44, 179, 237, 0.08), transparent 65%),
    linear-gradient(180deg, rgba(12, 26, 54, 0.48), rgba(9, 17, 36, 0.3));
}

.gl-section-head {
  max-width: 720px;
  margin: 0 auto 56px;
  text-align: center;
}

.gl-kicker {
  color: var(--gl-blue);
  font-family: var(--gl-mono);
  font-size: 11.5px;
  font-weight: 600;
  letter-spacing: 0.15em;
  text-transform: uppercase;
}

.gl-section h2,
.gl-workflow-copy h2 {
  margin: 14px 0 0;
  color: var(--gl-text);
  font-size: clamp(2rem, 3.5vw, 3rem);
  font-weight: 600;
  line-height: 1.06;
  letter-spacing: -0.035em;
}

.gl-section-lede {
  margin: 18px 0 0;
  color: var(--gl-text-2);
  font-size: 16.5px;
  line-height: 1.68;
}

.gl-section-head .gl-section-lede {
  max-width: 620px;
  margin-left: auto;
  margin-right: auto;
}

/* ---------- bento ---------- */
.gl-bento {
  display: grid;
  grid-template-columns: repeat(12, minmax(0, 1fr));
  gap: 20px;
}

.gl-card {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 26px;
  overflow: hidden;
  border-radius: 22px;
  border: 1px solid rgba(118, 159, 240, 0.15);
  background: linear-gradient(180deg, rgba(16, 31, 58, 0.86) 0%, rgba(10, 21, 42, 0.92) 100%);
  box-shadow: 0 26px 54px rgba(0, 0, 0, 0.24), inset 0 1px 0 rgba(255, 255, 255, 0.04);
  transition: transform 0.25s ease, border-color 0.25s ease;
}

.gl-card::before {
  content: "";
  position: absolute;
  inset: 0;
  background: radial-gradient(440px 240px at 88% 0%, rgba(44, 179, 237, 0.11), transparent 72%);
  pointer-events: none;
}

.gl-card:hover {
  transform: translateY(-3px);
  border-color: rgba(44, 179, 237, 0.34);
}

.gl-card-7 {
  grid-column: span 7;
}

.gl-card-5 {
  grid-column: span 5;
}

.gl-card-copy {
  position: relative;
  z-index: 1;
}

.gl-card-icon {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  margin-bottom: 15px;
  border-radius: 12px;
  border: 1px solid rgba(44, 179, 237, 0.24);
  background: rgba(44, 179, 237, 0.1);
  color: var(--gl-blue);
}

.gl-card h3 {
  margin: 0 0 9px;
  color: var(--gl-text);
  font-size: 20px;
  font-weight: 600;
  line-height: 1.28;
  letter-spacing: -0.022em;
}

.gl-card p {
  margin: 0;
  color: var(--gl-text-2);
  font-size: 14.5px;
  line-height: 1.68;
}

.gl-card code {
  padding: 1px 5px;
  border-radius: 5px;
  border: 1px solid rgba(44, 179, 237, 0.14);
  background: rgba(44, 179, 237, 0.08);
  color: #9fe0fb;
  font-family: var(--gl-mono);
  font-size: 0.86em;
}

.gl-card kbd {
  display: inline-block;
  padding: 1px 6px;
  border-radius: 5px;
  border: 1px solid rgba(196, 208, 235, 0.24);
  background: rgba(13, 26, 46, 0.8);
  color: #e8efff;
  font-family: var(--gl-mono);
  font-size: 0.82em;
  line-height: 1.45;
  box-shadow: 0 1px 0 rgba(0, 0, 0, 0.3);
}

.gl-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  margin-top: 15px;
}

.gl-tags span,
.gl-chain span {
  padding: 4px 9px;
  border-radius: 999px;
  border: 1px solid rgba(118, 159, 240, 0.2);
  background: rgba(118, 159, 240, 0.07);
  color: #aebbd8;
  font-family: var(--gl-mono);
  font-size: 10.5px;
  letter-spacing: 0.02em;
  line-height: 1.4;
}

.gl-chain {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin-top: 15px;
}

.gl-chain i {
  color: var(--gl-text-3);
  font-style: normal;
  font-size: 11px;
}

.gl-card-media {
  position: relative;
  z-index: 1;
  margin-top: auto;
  overflow: hidden;
  border-radius: 14px;
  border: 1px solid rgba(196, 208, 235, 0.16);
  background: #0b162b;
  box-shadow: 0 18px 38px rgba(0, 0, 0, 0.36);
}

.gl-card-media img {
  display: block;
  width: 100%;
  height: 100%;
}

.gl-media-cuno {
  aspect-ratio: 600 / 271;
}

.gl-media-cuno img,
.gl-media-multi img,
.gl-media-editor img {
  object-fit: cover;
}

.gl-media-multi {
  aspect-ratio: 600 / 398;
}

.gl-media-workflow {
  aspect-ratio: 600 / 142;
}

.gl-media-editor {
  aspect-ratio: 16 / 10;
}

.gl-media-editor img {
  object-position: 50% 22%;
}

.gl-media-wordpicker {
  aspect-ratio: 16 / 11;
}

.gl-media-dict {
  aspect-ratio: 16 / 10;
}

.gl-media-wordpicker img,
.gl-media-dict img {
  object-fit: contain;
  padding: 8px;
}

/* ---------- workflow section ---------- */
.gl-workflow-grid {
  display: grid;
  grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.08fr);
  align-items: center;
  gap: 56px;
}

.gl-check-list {
  display: grid;
  gap: 11px;
  margin: 26px 0 0;
  padding: 0;
  list-style: none;
}

.gl-check-list li {
  position: relative;
  padding-left: 28px;
  color: #bdc9e0;
  font-size: 14.5px;
  line-height: 1.55;
}

.gl-check-list li::before {
  content: "";
  position: absolute;
  left: 0;
  top: 2px;
  width: 17px;
  height: 17px;
  border-radius: 50%;
  border: 1px solid rgba(44, 179, 237, 0.35);
  background:
    linear-gradient(45deg, transparent 44%, var(--gl-blue) 44%, var(--gl-blue) 56%, transparent 56%) 5px 8px / 4px 4px no-repeat,
    linear-gradient(-45deg, transparent 44%, var(--gl-blue) 44%, var(--gl-blue) 56%, transparent 56%) 8px 6px / 6px 6px no-repeat,
    rgba(44, 179, 237, 0.1);
}

.gl-check-list code {
  color: #9fe0fb;
  font-family: var(--gl-mono);
  font-size: 0.88em;
}

.gl-recipes {
  display: grid;
  gap: 8px;
  margin: 28px 0 26px;
}

.gl-recipe {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 11px 13px;
  border-radius: 12px;
  border: 1px solid rgba(118, 159, 240, 0.13);
  background: rgba(11, 22, 43, 0.62);
}

.gl-recipe-head {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 104px;
}

.gl-recipe-head strong {
  color: var(--gl-text);
  font-size: 13px;
  font-weight: 600;
  white-space: nowrap;
}

.gl-recipe-head span {
  color: var(--gl-blue);
  font-family: var(--gl-mono);
  font-size: 10px;
  letter-spacing: 0.03em;
}

.gl-recipe-steps {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  align-items: center;
  gap: 5px;
}

.gl-recipe-steps span {
  padding: 3px 7px;
  border-radius: 6px;
  background: rgba(118, 159, 240, 0.08);
  color: #aebbd8;
  font-family: var(--gl-mono);
  font-size: 10px;
  line-height: 1.4;
  white-space: nowrap;
}

.gl-recipe-steps i {
  color: var(--gl-text-3);
  font-style: normal;
  font-size: 10px;
}

.gl-code-card {
  overflow: hidden;
  border-radius: 18px;
  border: 1px solid rgba(196, 208, 235, 0.2);
  background: #0a1529;
  box-shadow:
    0 0 0 1px rgba(44, 179, 237, 0.06),
    0 34px 70px rgba(0, 0, 0, 0.52),
    0 0 64px rgba(44, 179, 237, 0.1);
}

.gl-code-head {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  border-bottom: 1px solid rgba(118, 159, 240, 0.12);
  background: rgba(13, 26, 46, 0.8);
}

.gl-traffic {
  display: flex;
  gap: 6px;
}

.gl-traffic i {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: #2b3a58;
}

.gl-traffic i:first-child {
  background: #4b3a44;
}

.gl-traffic i:nth-child(2) {
  background: #4a4535;
}

.gl-traffic i:nth-child(3) {
  background: #2f4a43;
}

.gl-code-file {
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 11.5px;
  letter-spacing: 0.02em;
}

.gl-code-copy {
  margin-left: auto;
  padding: 5px 9px;
  border-radius: 7px;
  border: 1px solid rgba(118, 159, 240, 0.18);
  background: rgba(118, 159, 240, 0.07);
  color: var(--gl-text-2);
  font-family: var(--gl-mono);
  font-size: 10.5px;
  cursor: pointer;
  transition: color 0.2s ease, border-color 0.2s ease;
}

.gl-code-copy:hover {
  color: var(--gl-text);
  border-color: rgba(44, 179, 237, 0.4);
}

.gl-code {
  margin: 0;
  padding: 22px 22px 20px;
  overflow-x: auto;
  color: #c7d3ea;
  font-family: var(--gl-mono);
  font-size: 12.5px;
  line-height: 1.72;
  tab-size: 2;
}

.gl-code code {
  font-family: inherit;
  white-space: pre;
}

.tok-table {
  color: #e0af68;
}

.tok-key {
  color: #8fb8ff;
}

.tok-str {
  color: #9ece6a;
}

.tok-fn {
  color: #c4a7ff;
}

.tok-num {
  color: #f6a96b;
}

.tok-prompt {
  color: var(--gl-blue);
  font-weight: 700;
}

.tok-out {
  color: #7f8eae;
}

.gl-code-foot {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 18px;
  padding: 12px 20px;
  border-top: 1px solid rgba(118, 159, 240, 0.12);
  background: rgba(13, 26, 46, 0.55);
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 10.5px;
  letter-spacing: 0.03em;
}

.gl-code-foot span::before {
  content: "·";
  margin-right: 8px;
  color: var(--gl-blue);
}

/* ---------- customize ---------- */
.gl-custom-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 20px;
}

.gl-custom-card {
  display: flex;
  flex-direction: column;
  min-height: 280px;
  padding: 26px;
  border-radius: 22px;
  border: 1px solid rgba(118, 159, 240, 0.15);
  background:
    radial-gradient(420px 220px at 100% 0%, rgba(118, 159, 240, 0.09), transparent 70%),
    linear-gradient(180deg, rgba(16, 31, 58, 0.78) 0%, rgba(10, 21, 42, 0.9) 100%);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04);
}

.gl-custom-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 16px;
}

.gl-custom-head h3 {
  margin: 0;
  color: var(--gl-text);
  font-size: 19px;
  font-weight: 600;
  letter-spacing: -0.02em;
}

.gl-custom-head span {
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 10.5px;
  letter-spacing: 0.02em;
  text-align: right;
}

.gl-custom-card p {
  margin: 10px 0 20px;
  color: var(--gl-text-2);
  font-size: 14.5px;
  line-height: 1.68;
}

.gl-custom-card p code {
  color: #9fe0fb;
  font-family: var(--gl-mono);
  font-size: 0.88em;
}

.gl-swatches {
  display: flex;
  gap: 9px;
  margin-bottom: 20px;
}

.gl-swatches i {
  width: 28px;
  height: 28px;
  border-radius: 9px;
  background: var(--swatch);
  border: 1px solid rgba(255, 255, 255, 0.14);
  box-shadow: 0 6px 14px rgba(0, 0, 0, 0.35);
}

.gl-theme-demo {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  margin-top: auto;
  padding: 16px;
  border-radius: 14px;
  border: 1px solid rgba(118, 159, 240, 0.14);
  background: #0a1428;
}

.gl-demo-hint {
  flex: none;
  padding: 5px 8px;
  border-radius: 6px;
  background: #769ff0;
  color: #111726;
  font-family: var(--gl-mono);
  font-size: 12px;
  font-weight: 700;
  box-shadow: 0 6px 16px rgba(0, 0, 0, 0.4), 0 0 18px rgba(118, 159, 240, 0.35);
}

.gl-demo-menu {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 11px 14px;
  border-radius: 8px;
  background: rgba(17, 23, 38, 0.92);
  border: 1px solid rgba(118, 159, 240, 0.12);
  font-family: var(--gl-mono);
  font-size: 11.5px;
  line-height: 1.5;
  color: #a3aed2;
}

.gl-demo-menu b {
  color: #e0af68;
  font-weight: 500;
}

.gl-demo-menu em {
  color: #769ff0;
  font-style: normal;
}

.gl-keycaps {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 20px;
}

.gl-keycaps span {
  display: inline-grid;
  place-items: center;
  min-width: 36px;
  height: 36px;
  padding: 0 10px;
  border-radius: 9px;
  border: 1px solid rgba(196, 208, 235, 0.22);
  border-bottom-color: rgba(196, 208, 235, 0.4);
  background: linear-gradient(180deg, #1a2c4c 0%, #101e36 100%);
  color: var(--gl-text);
  font-family: var(--gl-mono);
  font-size: 14px;
  font-weight: 600;
  box-shadow: 0 3px 0 rgba(0, 0, 0, 0.3);
}

.gl-snippet {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin-top: auto;
  padding: 14px 16px;
  border-radius: 13px;
  border: 1px solid rgba(118, 159, 240, 0.14);
  background: #0a1428;
  font-family: var(--gl-mono);
  font-size: 11.5px;
  line-height: 1.55;
  overflow-x: auto;
}

.gl-snippet code {
  color: #9ece6a;
  font-family: inherit;
  white-space: nowrap;
}

.gl-snippet code:first-child {
  color: #e0af68;
}

.gl-cli-strip {
  display: grid;
  grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.1fr);
  align-items: center;
  gap: 48px;
  margin-top: 56px;
  padding-top: 56px;
  border-top: 1px solid rgba(118, 159, 240, 0.12);
}

.gl-cli-copy h3 {
  margin: 12px 0 0;
  color: var(--gl-text);
  font-size: clamp(1.7rem, 2.7vw, 2.2rem);
  font-weight: 600;
  line-height: 1.12;
  letter-spacing: -0.03em;
}

.gl-cli-copy p {
  margin: 16px 0 22px;
  color: var(--gl-text-2);
  font-size: 15px;
  line-height: 1.68;
}

.gl-cli-copy p code {
  color: #9fe0fb;
  font-family: var(--gl-mono);
  font-size: 0.88em;
}

.gl-terminal {
  overflow: hidden;
  border-radius: 16px;
  border: 1px solid rgba(196, 208, 235, 0.18);
  background: #081222;
  box-shadow: 0 26px 56px rgba(0, 0, 0, 0.4), 0 0 44px rgba(44, 179, 237, 0.08);
}

.gl-terminal-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 11px 16px;
  border-bottom: 1px solid rgba(118, 159, 240, 0.12);
  background: rgba(13, 26, 46, 0.72);
  color: var(--gl-text-3);
  font-family: var(--gl-mono);
  font-size: 11px;
}

.gl-term-dots {
  display: flex;
  gap: 6px;
}

.gl-term-dots i {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #2b3a58;
}

.gl-terminal pre {
  margin: 0;
  padding: 20px 22px;
  overflow-x: auto;
  color: #d3def3;
  font-family: var(--gl-mono);
  font-size: 12px;
  line-height: 1.8;
}

.gl-terminal code {
  font-family: inherit;
  white-space: pre;
}

/* ---------- CTA ---------- */
.gl-cta-section {
  padding: 40px 0 96px;
}

.gl-cta-panel {
  position: relative;
  overflow: hidden;
  padding: 64px 28px 58px;
  border-radius: 30px;
  border: 1px solid rgba(44, 179, 237, 0.26);
  background:
    radial-gradient(620px 360px at 50% 0%, rgba(44, 179, 237, 0.18), transparent 68%),
    radial-gradient(520px 320px at 100% 100%, rgba(118, 159, 240, 0.14), transparent 70%),
    linear-gradient(160deg, #0d1b36 0%, #0a1529 100%);
  text-align: center;
  box-shadow: 0 34px 70px rgba(0, 0, 0, 0.35), inset 0 1px 0 rgba(255, 255, 255, 0.06);
}

.gl-cta-bg {
  position: absolute;
  inset: 0;
  pointer-events: none;
  opacity: 0.8;
}

.gl-cta-tile {
  position: relative;
  display: grid;
  place-items: center;
  width: 84px;
  height: 84px;
  margin: 0 auto 22px;
  border-radius: 24px;
  background: var(--gl-surface);
  border: 1px solid rgba(44, 179, 237, 0.32);
  box-shadow: 0 22px 42px rgba(0, 0, 0, 0.5), 0 0 46px rgba(44, 179, 237, 0.24), inset 0 2px 0 rgba(255, 255, 255, 0.07);
}

.gl-cta-tile img {
  display: block;
  width: 56px;
  height: 56px;
}

.gl-cta-panel h2 {
  position: relative;
  margin: 0;
  color: var(--gl-text);
  font-size: clamp(2.1rem, 4vw, 3.2rem);
  font-weight: 600;
  line-height: 1.05;
  letter-spacing: -0.04em;
}

.gl-cta-panel p {
  position: relative;
  max-width: 520px;
  margin: 16px auto 0;
  color: var(--gl-text-2);
  font-size: 16px;
  line-height: 1.65;
}

.gl-cta-panel kbd {
  display: inline-block;
  padding: 1px 7px;
  border-radius: 6px;
  border: 1px solid rgba(196, 208, 235, 0.24);
  background: rgba(13, 26, 46, 0.8);
  color: #e8efff;
  font-family: var(--gl-mono);
  font-size: 0.82em;
}

.gl-cta-row {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 12px;
  margin-top: 28px;
}

.gl-install-center {
  position: relative;
  margin-top: 22px;
}

/* ---------- footer ---------- */
.gl-footer {
  border-top: 1px solid rgba(118, 159, 240, 0.12);
  background: rgba(7, 13, 27, 0.72);
  padding: 44px 0 26px;
}

.gl-footer-inner {
  display: flex;
  justify-content: space-between;
  gap: 40px;
}

.gl-footer-brand {
  max-width: 320px;
}

.gl-footer-brand p {
  margin: 14px 0 0;
  color: var(--gl-text-3);
  font-size: 13px;
  line-height: 1.65;
}

.gl-footer-links {
  display: flex;
  gap: 64px;
}

.gl-footer-links > div {
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.gl-footer-links span {
  margin-bottom: 3px;
  color: var(--gl-text);
  font-family: var(--gl-mono);
  font-size: 10.5px;
  letter-spacing: 0.12em;
  text-transform: uppercase;
}

.gl-footer-links a {
  color: var(--gl-text-3);
  font-size: 13.5px;
  transition: color 0.2s ease;
}

.gl-footer-links a:hover {
  color: var(--gl-blue);
}

.gl-footer-bottom {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  margin-top: 36px;
  padding-top: 18px;
  border-top: 1px solid rgba(118, 159, 240, 0.09);
  color: #6e7d9c;
  font-family: var(--gl-mono);
  font-size: 10.5px;
  letter-spacing: 0.02em;
}

/* ---------- responsive ---------- */
@media (max-width: 1024px) {
  .gl-hero-grid {
    gap: 24px;
  }

  .gl-hero-art {
    height: 520px;
  }

  .gl-shot-a {
    width: 196px;
    left: 12px;
    top: 138px;
  }

  .gl-shot-b {
    width: 214px;
    right: 0;
    top: 54px;
  }

  .gl-art-tile {
    width: 84px;
    height: 84px;
    border-radius: 23px;
  }

  .gl-art-tile img {
    width: 58px;
    height: 58px;
  }

  .gl-trigger-pill {
    left: 40px;
  }

  .gl-workflow-grid {
    gap: 36px;
  }
}

@media (max-width: 900px) {
  .gl-nav-links {
    display: none;
  }

  .gl-menu-btn {
    display: inline-flex;
  }

  .gl-mobile-menu {
    display: flex;
  }

  .gl-hero {
    padding-top: 46px;
  }

  .gl-hero-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: 36px;
    padding-bottom: 46px;
  }

  .gl-hero-copy {
    max-width: 640px;
  }

  .gl-hero-art {
    width: min(100%, 520px);
    height: 520px;
    margin: 0 auto;
  }

  .gl-shot-a {
    width: 210px;
    left: 10%;
    top: 126px;
  }

  .gl-shot-b {
    width: 230px;
    right: 6%;
    top: 40px;
  }

  .gl-art-tile {
    left: 2%;
  }

  .gl-trigger-pill {
    left: 20%;
  }

  .gl-strip-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .gl-strip-grid > div {
    padding: 18px 20px;
    border-left: 0;
  }

  .gl-strip-grid > div:nth-child(even) {
    padding-left: 24px;
    border-left: 1px solid rgba(118, 159, 240, 0.1);
  }

  .gl-strip-grid > div:nth-child(-n + 2) {
    border-bottom: 1px solid rgba(118, 159, 240, 0.08);
  }

  .gl-strip-grid > div:first-child {
    padding-left: 0;
  }

  .gl-lean-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    row-gap: 22px;
  }

  .gl-lean-grid > div {
    padding: 0;
    border-left: 0;
  }

  .gl-card-7,
  .gl-card-5 {
    grid-column: span 12;
  }

  .gl-workflow-grid,
  .gl-cli-strip {
    grid-template-columns: minmax(0, 1fr);
    gap: 36px;
  }

  .gl-cli-strip {
    gap: 28px;
  }

  .gl-section {
    padding: 82px 0;
  }
}

@media (max-width: 720px) {
  .gl-container {
    width: min(calc(100% - 32px), var(--gl-max));
  }

  .gl-nav-inner {
    height: 60px;
  }

  .gl-brand-name {
    font-size: 17px;
  }

  .gl-lean {
    padding: 36px 0 40px;
  }

  .gl-lean-grid {
    grid-template-columns: minmax(0, 1fr);
    row-gap: 18px;
  }

  .gl-nav-actions .gl-btn-sm {
    display: none;
  }

  .gl-hero {
    padding-top: 34px;
  }

  .gl-hero h1 {
    font-size: clamp(2.15rem, 9.4vw, 3rem);
  }

  .gl-lede {
    font-size: 15.5px;
  }

  .gl-cta-row {
    gap: 10px;
  }

  .gl-btn-lg {
    height: 46px;
    padding: 0 18px;
    font-size: 14px;
  }

  .gl-install {
    font-size: 11.5px;
    width: 100%;
  }

  .gl-meta-row {
    font-size: 10.5px;
  }

  .gl-meta-sep {
    display: none;
  }

  .gl-hero-art {
    height: 430px;
  }

  .gl-shot-a {
    width: 168px;
    left: 4%;
    top: 108px;
  }

  .gl-shot-b {
    width: 186px;
    right: 2%;
    top: 34px;
  }

  .gl-art-tile {
    width: 70px;
    height: 70px;
    left: 2%;
    top: 0;
    border-radius: 19px;
  }

  .gl-art-tile img {
    width: 48px;
    height: 48px;
  }

  .gl-trigger-pill {
    left: 12%;
    bottom: -2px;
    padding: 7px 10px 7px 8px;
    font-size: 10.5px;
  }

  .gl-chip-a {
    left: 36%;
    top: 15%;
  }

  .gl-chip-b {
    right: 14%;
    bottom: 9%;
  }

  .gl-section {
    padding: 68px 0;
  }

  .gl-section-head {
    margin-bottom: 38px;
  }

  .gl-card,
  .gl-custom-card {
    padding: 20px;
    border-radius: 18px;
  }

  .gl-card h3 {
    font-size: 18.5px;
  }

  .gl-recipe {
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  .gl-recipe-steps {
    justify-content: flex-start;
  }

  .gl-code {
    padding: 18px 16px;
    font-size: 11px;
  }

  .gl-code-foot {
    padding: 11px 16px;
    gap: 6px 12px;
  }

  .gl-custom-grid {
    grid-template-columns: minmax(0, 1fr);
  }

  .gl-custom-card {
    min-height: 0;
  }

  .gl-custom-head {
    flex-direction: column;
    gap: 4px;
  }

  .gl-custom-head span {
    text-align: left;
  }

  .gl-cli-strip {
    margin-top: 44px;
    padding-top: 44px;
  }

  .gl-terminal pre {
    padding: 16px;
    font-size: 10.5px;
  }

  .gl-cta-section {
    padding: 24px 0 68px;
  }

  .gl-cta-panel {
    padding: 44px 18px 38px;
    border-radius: 24px;
  }

  .gl-install-center {
    width: auto;
    max-width: 100%;
  }

  .gl-footer-inner {
    flex-direction: column;
    gap: 30px;
  }

  .gl-footer-links {
    gap: 48px;
  }

  .gl-footer-bottom {
    flex-direction: column;
    gap: 6px;
    margin-top: 28px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .gl-shot-a,
  .gl-shot-b {
    animation: none;
  }

  .gl-btn,
  .gl-card,
  .gl-text-link {
    transition: none;
  }
}
</style>
