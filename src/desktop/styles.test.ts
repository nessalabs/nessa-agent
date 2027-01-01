import { readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative } from "node:path"
import { fileURLToPath } from "node:url"
import { expect, it } from "vitest"
import { classes, marks } from "./split-panes"
import { paneLimits } from "./split-panes/model/pane-layout"

const styles = readFileSync(new URL("./styles.css", import.meta.url), "utf8")

it("glides without overshoot: the composer lands, and never passes its place", () => {
  const curve = /--desktop-glide:\s*linear\(([^)]*)\)/.exec(styles)?.[1]
  expect(curve).toBeDefined()
  const points = (curve ?? "").split(",").map((value) => Number.parseFloat(value))
  expect(points.at(0)).toBe(0)
  expect(points.at(-1)).toBe(1)
  expect(Math.max(...points)).toBeLessThanOrEqual(1 + 1 / 600)
  expect(points.every((point, index) => index === 0 || point >= points[index - 1])).toBe(
    true,
  )
})

it("moves panes and side columns on one drawer motion, instant with reduced motion", () => {
  const token = (sheet: string, name: string) =>
    new RegExp(`${name}:\\s*(\\d+)ms`).exec(sheet)?.[1]
  const full = styles.slice(
    0,
    styles.indexOf(':root[data-motion="reduced"] [data-surface]'),
  )
  const reduced = /:root\[data-motion="reduced"\] \[data-surface\] \{([^}]*)\}/.exec(
    styles,
  )?.[1]
  expect(token(full, "--desktop-flight")).toBe(token(full, "--desktop-drawer"))
  expect(Number(token(full, "--desktop-drawer"))).toBe(340)
  expect(token(reduced ?? "", "--desktop-flight")).toBe("0")
  expect(token(reduced ?? "", "--desktop-drawer")).toBe("0")
  const slow = Number(token(full, "--desktop-slow"))
  expect(slow).toBeGreaterThanOrEqual(200)
  expect(slow).toBeLessThan(300)
  for (const name of ["--desktop-base", "--desktop-slow", "--desktop-arrival"]) {
    expect(Number(token(full, name)), name).toBeGreaterThan(0)
    expect(token(reduced ?? "", name), name).toBe("0")
  }
})

it("keeps the surfaces' element resets weightless, so no component's own colour loses to them", () => {
  const sheets = [
    "./styles.css",
    "./workspace/ui/chrome/chrome.css",
    "./settings/ui/settings.css",
  ].map((path) => readFileSync(new URL(path, import.meta.url), "utf8"))
  const weighty =
    /^[ \t]*\.(?:workspace|settings)\s+(?:button|input|textarea|a|:focus-visible)\b[^{]*\{/gm
  expect(sheets.flatMap((sheet) => sheet.match(weighty) ?? [])).toEqual([])
})

it("starts titlebar-row content at the one safe area, never at a length of its own", () => {
  expect(styles).toMatch(
    /--desktop-titlebar-safe-start:\s*calc\(\s*var\(--desktop-window-controls-inset\)/,
  )
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8")
  const rules = [
    [
      read("./workspace/ui/chrome/chrome.css"),
      ".workspace-titlebar {",
      "var(--desktop-window-controls-inset)",
    ],
    [
      read("./settings/ui/settings.css"),
      ".settings-titlebar {",
      "var(--desktop-window-controls-inset)",
    ],
  ] as const
  for (const [sheet, selector, start] of rules) {
    const body = sheet.slice(sheet.indexOf(selector)).split("}")[0]
    expect(body, selector).toContain(`padding-left: ${start}`)
  }
})

it("gives a below column title the block the bar holds", () => {
  const sheet = readFileSync(new URL("./ui/column-header.css", import.meta.url), "utf8")
  const selector = `.desktop-column-bar,
.desktop-column-title[data-placement="below"]`
  expect(sheet).toContain(selector)
  const body = sheet.slice(sheet.indexOf(selector)).split("}")[0]
  expect(body).toContain("--desktop-column-title-block:")
})

it("starts an inline column title after the window's controls wherever they stand over its column", () => {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8")
  const rules = [
    [
      read("./settings/ui/settings.css"),
      '.settings[data-sidebar="closed"] .settings-bar {',
    ],
  ] as const
  for (const [sheet, selector] of rules) {
    expect(sheet, selector).toContain(selector)
    const body = sheet.slice(sheet.indexOf(selector)).split("}")[0]
    expect(body, selector).toMatch(
      /padding-left:[^;]*var\(--desktop-titlebar-safe-start\)/,
    )
  }
})

it("keeps the list's inline title out from under the window's controls while a drop would fold the sidebar", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/session-list/session-list.css", import.meta.url),
    "utf8",
  )
  const selector = `.workspace[${marks.takesSpare}][data-sidebar="open"]`
  expect(sheet).toContain(selector)
  const body = sheet.slice(sheet.indexOf(selector)).split("}")[0]
  expect(body).toContain(".desktop-column-title")
  expect(body).toMatch(/opacity:\s*0;/)
})

it("spells every split-panes name a host uses as split-panes publishes it", () => {
  const published = new Set<string>([...Object.values(marks), ...Object.values(classes)])
  const family =
    /(?<![/\w-])(?:data-(?:split|drag)|split-panes)-[a-z][a-z-]*(?![\w-]|\.(?:test\.)?(?:css|tsx?|mjs)\b)/g
  const viaDataset = /\bdataset\.((?:split|drag)[A-Z]\w*)/g
  const kebab = (camel: string) =>
    `data-${camel.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`
  const desktop = fileURLToPath(new URL(".", import.meta.url))
  const root = join(desktop, "../..")
  const walk = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) return name === "split-panes" ? [] : walk(path)
      return /\.(css|tsx?|mjs)$/.test(name) ? [path] : []
    })
  const files = [...walk(desktop), ...walk(join(root, "verification/eval/desktop"))]
  const unpublished = files.flatMap((path) =>
    [
      ...[...readFileSync(path, "utf8").matchAll(family)].map((match) => match[0]),
      ...[...readFileSync(path, "utf8").matchAll(viaDataset)].map((match) =>
        kebab(match[1]),
      ),
    ]
      .filter((name) => !published.has(name))
      .map((name) => `${relative(root, path)}: ${name}`),
  )
  expect(unpublished).toEqual([])
  for (const name of published)
    expect(name).toMatch(/^(?:data-(?:split|drag)|split-panes)-/)
})

it("previews a fold on the attribute the drag sets, in every sheet that previews one", () => {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8")
  for (const path of [
    "./workspace/ui/chrome/chrome.css",
    "./workspace/ui/session-list/session-list.css",
  ]) {
    const sheet = read(path)
    const named = [...sheet.matchAll(/\[(data-drag-[a-z-]+)\]\[data-sidebar/g)].map(
      (match) => match[1],
    )
    expect(named.length, path).toBeGreaterThan(0)
    for (const name of named) expect(name, path).toBe(marks.takesSpare)
  }
})

it("names what a flight restyles, so beginning one restyles a few elements, not every one in every pane", () => {
  const sheet = ["./workspace/ui/panes/panes.css", "./split-panes/ui/split-panes.css"]
    .map((path) => readFileSync(new URL(path, import.meta.url), "utf8"))
    .join("\n")
  const marked = (name: string) =>
    sheet.match(new RegExp(String.raw`^[^{}/]*\[${name}\][^{]*\{`, "gm")) ?? []
  for (const name of [marks.flipping, marks.measuring, marks.flying, marks.reflow])
    expect(marked(name).length, name).toBeGreaterThan(0)
  const flightRules = [
    marks.flipping,
    marks.measuring,
    marks.flying,
    marks.reflow,
  ].flatMap(marked)
  for (const rule of flightRules) expect(rule, rule).not.toMatch(/(?:>|\s)\*\s*(?:,|\{)/)
})

it("moves a drop's placeholder by transform, not by laying out its size", () => {
  const sheet = readFileSync(
    new URL("./split-panes/ui/split-panes.css", import.meta.url),
    "utf8",
  )
  const body = sheet.slice(sheet.indexOf(".split-panes-placeholder {")).split("}")[0]
  const transition = body.match(/transition:[^;]*/)?.[0] ?? ""
  expect(transition).toMatch(/^transition:\s*transform\b/)
  expect(transition).not.toMatch(/\b(?:width|height)\b/)
  const background = body.match(/background:[^;]*/)?.[0] ?? ""
  expect(background).toMatch(/var\(--background\)/)
  expect(background).not.toMatch(/transparent/)
  expect(body).not.toMatch(/animation:/)
  expect(body).toMatch(/will-change:\s*transform/)
})

it("lifts a drag's copy without painting a shadow", () => {
  const sheet = readFileSync(
    new URL("./split-panes/ui/split-panes.css", import.meta.url),
    "utf8",
  )
  const body = sheet.slice(sheet.indexOf(".split-panes-ghost {")).split("}")[0]
  const shadow = body.match(/box-shadow:[^;]*/)?.[0] ?? ""
  expect(shadow).toMatch(/box-shadow:\s*none/)
  expect(body).toMatch(/opacity:\s*1\b/)
  expect(body).toMatch(/background:\s*var\(--background\)/)
  expect(body).not.toMatch(/will-change/)
  const waiting = sheet
    .slice(sheet.indexOf(".split-panes-ghost[data-drag-waiting] {"))
    .split("}")[0]
  expect(waiting).toMatch(/content-visibility:\s*hidden/)
  expect(waiting).not.toMatch(/will-change/)
  const shown = sheet
    .slice(sheet.indexOf(".split-panes-ghost:not([data-drag-waiting]) {"))
    .split("}")[0]
  expect(shown).toMatch(/will-change:\s*transform/)
  const band = sheet.slice(sheet.indexOf(`${classes.ghost} {`)).split("}")[0]
  expect(band).toMatch(/contain:\s*strict/)
  expect(band).not.toMatch(/height:/)
  const picture = sheet.slice(sheet.indexOf(".split-panes-ghost * {")).split("}")[0]
  expect(picture).toMatch(/container-type:\s*normal\s*!important/)
  expect(picture).toMatch(/container-name:\s*none\s*!important/)
  expect(picture).toMatch(/box-shadow:\s*none\s*!important/)
  expect(picture).toMatch(/(?:^|[;\n])\s*filter:\s*none\s*!important/)
  expect(sheet).not.toMatch(
    /\.split-panes-ghost \.workspace-pane-body\s*\{[^}]*content-visibility:\s*hidden/,
  )
})

it("paints the drifting lights as a scaled texture, not a live blur", () => {
  const body = styles.slice(styles.indexOf(".desktop-ambient {")).split("}")[0]
  expect(body).toMatch(/--ambient-texture:\s*192px/)
  expect(body).not.toMatch(/will-change/)
  expect(styles).not.toContain("filter: blur(80px)")
  expect(styles).not.toContain(".desktop-ambient::before")
  const light = styles.slice(styles.indexOf(".desktop-ambient-light {")).split("}")[0]
  expect(light).toMatch(/width:\s*var\(--ambient-texture\)/)
  expect(light).toMatch(/will-change:\s*transform/)
  expect(light).toMatch(/transform:\s*scale\(var\(--ambient-scale\)\)/)
  const drift = styles.slice(styles.indexOf("@keyframes desktop-drift {")).split("}")
  const frames = `${drift[0]}} ${drift[1]}}`
  expect(frames).toContain("translate3d(6vw, 4vh, 0)")
  expect(frames).toContain("scale(var(--ambient-scale))")
  expect(frames).toContain("scale(calc(var(--ambient-scale) * 1.08))")
  const low = styles.slice(styles.indexOf(".desktop-ambient-light-low {")).split("}")[0]
  expect(low).toMatch(/animation-duration:\s*36s/)
  expect(low).toMatch(/animation-direction:\s*alternate-reverse/)
})

it("holds the drifting light still while panes travel and when motion is reduced", () => {
  const selector =
    ":root:is([data-drag-pressing], [data-drag-reflow], [data-split-flipping])\n  .desktop-ambient-light {"
  expect(styles).toContain(selector)
  const body = styles.slice(styles.indexOf(selector)).split("}")[0]
  expect(body).toMatch(/animation-play-state:\s*paused/)
  expect(styles).toContain(':root[data-drift="still"] .desktop-ambient-light {')
  expect(styles).toContain(':root[data-motion="reduced"] .desktop-ambient-light,')
  const layouts = readFileSync(
    new URL("./workspace/ui/layouts/layouts.css", import.meta.url),
    "utf8",
  )
  const covered =
    ".workspace-window:has(.workspace-overview-layer[data-covered]) .desktop-ambient {"
  expect(layouts).toContain(covered)
  expect(layouts.slice(layouts.indexOf(covered)).split("}")[0]).toMatch(
    /content-visibility:\s*hidden/,
  )
})

it("drops the composer's blur while a drag is carried and keeps the sidebar treatment stable", () => {
  const selector =
    ":root[data-drag-pressing] .desktop-composer,\n:root[data-drag-blur] .desktop-composer {"
  expect(styles).toContain(selector)
  const body = styles.slice(styles.indexOf(selector)).split("}")[0]
  expect(body).toMatch(/backdrop-filter:\s*none/)
  expect(body).toMatch(/background:\s*var\(--background\)/)
  expect(styles).not.toContain(":root[data-drag-pressing]\n  :is(.workspace-sidebar")
  expect(styles).not.toContain(
    ".workspace[data-overview-glass]\n  :is(.workspace-sidebar",
  )
  const grain = styles
    .slice(styles.indexOf(":root[data-drag-pressing] .desktop-grain {"))
    .split("}")[0]
  expect(grain).toMatch(/visibility:\s*hidden/)
  expect(styles).not.toContain(":root[data-drag-pressing] .workspace-sidebar {")
  const rows = readFileSync(
    new URL("./workspace/ui/source-list/source-list.css", import.meta.url),
    "utf8",
  )
  const row = rows
    .slice(
      rows.indexOf(
        '.workspace[data-overview-glass]\n  .workspace-sidebar\n  :is([data-slot="sidebar-menu-item-row"] > [data-size], .workspace-thread-row) {',
      ),
    )
    .split("}")[0]
  expect(row).toMatch(/transition:\s*none/)
  const quiet = rows
    .slice(
      rows.indexOf(
        '> [data-size][data-active="true"]:not(.agents-overview-entry),\n.workspace[data-overview-glass] .workspace-sidebar .workspace-thread-row[data-selected] {',
      ),
    )
    .split("}")[0]
  expect(quiet).toMatch(/background:\s*transparent/)
  expect(quiet).not.toMatch(/font-weight/)
})

it("lays the grain on as a flat veil, not an overlay blend", () => {
  const body = styles.slice(styles.indexOf(".desktop-grain {")).split("}")[0]
  expect(body).toMatch(/mix-blend-mode:\s*normal/)
  expect(body).not.toMatch(/overlay/)
})

it("does not paint a carried pane's conversation on the frame it lifts", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/panes/panes.css", import.meta.url),
    "utf8",
  )
  const normalized = sheet.replace(/\s+/g, " ")
  const lifted = normalized
    .slice(
      normalized.indexOf(
        ".workspace:not([data-drag-card]) .workspace-pane[data-drag-lifted] > .workspace-pane-header,",
      ),
    )
    .split("}")[0]
  expect(lifted).toMatch(/content-visibility:\s*hidden/)
  expect(lifted).not.toMatch(/opacity/)
  const slot = sheet
    .slice(
      sheet.indexOf(
        ".workspace:not([data-drag-card]) .workspace-pane[data-drag-lifted] {",
      ),
    )
    .split("}")[0]
  expect(slot).toMatch(/transition:\s*none/)
})

it("keeps conversation content and the pane's look visible while a layout moves", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/panes/panes.css", import.meta.url),
    "utf8",
  )
  const rules = sheet.replace(/\/\*[\s\S]*?\*\//g, "").split("}")
  const moving = rules.filter((rule) =>
    /data-(?:split-(?:measuring|flying|restoring)|drag-(?:reflow|settling))/.test(rule),
  )
  expect(moving.length).toBeGreaterThan(0)
  for (const rule of moving) {
    expect(rule).not.toMatch(
      /content-visibility:\s*hidden|visibility:\s*hidden|opacity:\s*0|display:\s*none/,
    )
    expect(rule).not.toMatch(/background:\s*var\(--background\)/)
    expect(rule).not.toMatch(/backdrop-filter:\s*none|box-shadow:\s*none/)
  }
})

it("shows a conversation at full strength the moment it appears: no entry fade or scale on a pane, the widget window or a peek", () => {
  const read = (path: string) =>
    readFileSync(new URL(path, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "")
  const panes = read("./workspace/ui/panes/panes.css")
  const overview = read("./workspace/ui/overview/overview.css")
  const rule = (sheet: string, selector: string) => {
    const at = sheet.indexOf(`\n${selector} {`)
    expect(at, selector).toBeGreaterThanOrEqual(0)
    return sheet.slice(at).split("}")[0]
  }
  for (const [sheet, selector] of [
    [panes, ".workspace-pane"],
    [panes, ".workspace-widget-window"],
    [overview, ".agents-peek"],
  ] as const) {
    expect(rule(sheet, selector), selector).not.toMatch(/animation\s*:/)
  }
})

it("keeps the list and the panes under the Agents overview laid out, and only what they hold unpainted", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/layouts/layouts.css", import.meta.url),
    "utf8",
  )
  expect(sheet).not.toMatch(/\[data-overview-covered\][^{]*\{[^}]*visibility/)
  expect(sheet).not.toMatch(/\[data-content="agents"\]/)
  const overview = readFileSync(
    new URL("./workspace/ui/overview/overview.css", import.meta.url),
    "utf8",
  )
  const surface = overview
    .slice(overview.indexOf(".agents-overview-surface {"))
    .split("}")[0]
  expect(surface).not.toMatch(/animation:|0 12px 40px/)
  const bare = overview
    .slice(overview.indexOf(".agents-overview-surface[data-bare] {"))
    .split("}")[0]
  expect(bare).toMatch(/background:\s*none/)
  expect(bare).toMatch(/box-shadow:\s*none/)
  const openLayer = sheet
    .slice(sheet.indexOf(".workspace-overview-layer[data-open] {"))
    .split("}")[0]
  expect(openLayer).not.toMatch(/background/)
  const coveredLayer = sheet
    .slice(sheet.indexOf(".workspace-overview-layer[data-covered] {"))
    .split("}")[0]
  expect(coveredLayer).toMatch(/background:\s*var\(--background\)/)
  expect(coveredLayer).not.toMatch(/desktop-pane-fill/)
  const everyCoveredRule = sheet.match(/\[data-overview-covered\][^{]*\{[^}]*\}/g) ?? []
  expect(everyCoveredRule).toEqual([])
  const underCover = [
    ...sheet
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .matchAll(/([^{}]*\[data-under-cover\][^{]*)\{([^}]*)\}/g),
  ]
  expect(
    underCover.map(([, selectors]) => selectors.replace(/\s+/g, " ").trim()),
  ).toEqual([
    "[data-under-cover] .workspace-pane-body, [data-under-cover] .workspace-list-scroll",
  ])
  expect(underCover[0]?.[2].replace(/\s+/g, " ").trim()).toBe(
    "content-visibility: hidden; contain-intrinsic-size: auto none;",
  )
  expect(overview).not.toMatch(/\.workspace-(?:list|chat)\b/)
})

it("places a pane with the formula paneBox computes", () => {
  const sheet = readFileSync(
    new URL("./split-panes/ui/split-panes.css", import.meta.url),
    "utf8",
  )
  const body = sheet
    .slice(sheet.indexOf(".split-panes-grid > [data-pane-key] {"))
    .split("}")[0]
  expect(body).toContain(
    "left: calc((100% - (var(--cn) - 1) * var(--g)) * var(--cx) + var(--ci) * var(--g))",
  )
  expect(body).toContain("width: calc((100% - (var(--cn) - 1) * var(--g)) * var(--cw))")
  expect(body).toContain(
    "top: calc((100% - (var(--rn) - 1) * var(--g)) * var(--ry) + var(--ri) * var(--g))",
  )
  expect(body).toContain("height: calc((100% - (var(--rn) - 1) * var(--g)) * var(--rh))")
})

const shortHomeRuleKeepsSliver = (source: string) =>
  /@container \(max-height: 520px\) \{\s*\.desktop-header:not\(\[data-sliver\]\) \{\s*display:\s*none/.test(
    source.replace(/\/\*[\s\S]*?\*\//g, " "),
  )

it("keeps a conversation's sliver of the header still, beneath the text, and out of short panes", () => {
  const body = (selector: string) => styles.slice(styles.indexOf(selector)).split("}")[0]
  expect(styles).toContain(".desktop-header[data-sliver] {")
  expect(body(".desktop-header[data-sliver] {")).toMatch(/z-index:\s*-1/)
  expect(body(".desktop-header[data-sliver] {")).toMatch(/pointer-events:\s*none/)
  expect(shortHomeRuleKeepsSliver(styles)).toBe(true)
  expect(styles).toMatch(
    /@container workspace-pane \(max-height: 219px\) \{\s*\.desktop-header\[data-sliver\] \{\s*display:\s*none/,
  )
})

it("rejects a short-home rule that also hides the conversation sliver", () => {
  const missingProtection = styles.replace(
    ".desktop-header:not([data-sliver]) {",
    ".desktop-header {",
  )
  expect(shortHomeRuleKeepsSliver(missingProtection)).toBe(false)
})

it("a commented-out short-home guard cannot replace the active protection", () => {
  const missingProtection = styles.replace(
    ".desktop-header:not([data-sliver]) {",
    ".desktop-header {",
  )
  const commentedGuard = `
    /* @container (max-height: 520px) {
      .desktop-header:not([data-sliver]) { display: none; }
    } */
  `
  expect(shortHomeRuleKeepsSliver(missingProtection + commentedGuard)).toBe(false)
})

it("a comment cannot join a split declaration into the short-home guard", () => {
  const splitDeclaration = styles.replace(
    /(\.desktop-header:not\(\[data-sliver\]\)\s*\{\s*)display:/,
    "$1dis/**/play:",
  )
  expect(shortHomeRuleKeepsSliver(splitDeclaration)).toBe(false)
})

it("keeps a running step's time on one line, whatever the pane's width", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/transcript/transcript.css", import.meta.url),
    "utf8",
  )
  const body = sheet.slice(sheet.indexOf(".workspace-live-time {")).split("}")[0]
  expect(body).toMatch(/white-space:\s*nowrap/)
  expect(body).toMatch(/flex-shrink:\s*0/)
})

it("puts nothing of a pane but its picture under the window's controls: its header is the titlebar row, stepping past them in the corner", () => {
  const panes = readFileSync(
    new URL("./workspace/ui/panes/panes.css", import.meta.url),
    "utf8",
  )
  const body = (sheet: string, selector: string) =>
    sheet.slice(sheet.indexOf(selector)).split("}")[0]
  expect(body(panes, ".workspace-pane {")).toMatch(
    /--workspace-pane-top:\s*calc\(max\(0, 1 - var\(--ri\)\) \* var\(--desktop-gutter\)\)/,
  )
  expect(body(panes, ".workspace-pane-header {")).toMatch(
    /height:\s*calc\(var\(--desktop-control-size\) \+ 2 \* var\(--desktop-control-inset\)\)/,
  )
  expect(body(panes, ".workspace-pane-header {")).toMatch(
    /margin:\s*var\(--workspace-pane-top\) 0/,
  )
  expect(body(panes, ".workspace-widget-window {")).toMatch(
    /--workspace-pane-top:\s*var\(--desktop-gutter\)/,
  )
  const corner = body(panes, ".workspace[data-panes-alone]\n  .workspace-pane:is(")
  expect(corner).toMatch(
    /\.workspace-pane-header \{\s*padding-left: var\(--desktop-titlebar-safe-start\)/,
  )
  expect(
    body(
      panes,
      ".workspace[data-panes-alone] .workspace-widget-window .workspace-pane-header {",
    ),
  ).toMatch(/padding-left: var\(--desktop-titlebar-safe-start\)/)
})

it("moves Settings' sidebar by transform, never by animating its width", () => {
  const sheet = readFileSync(
    new URL("./settings/ui/settings.css", import.meta.url),
    "utf8",
  )
  const body = sheet.slice(sheet.indexOf(".settings-sidebar {")).split("}")[0]
  expect(body).not.toMatch(/transition/)
})

it("draws a pill, a short fade and a focus ring from the window's tokens, not from literals", () => {
  const root = fileURLToPath(new URL(".", import.meta.url))
  const sheets = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory())
        return path === join(root, "settings") ? [] : sheets(path)
      return name.endsWith(".css") ? [path] : []
    })
  const literals = {
    pill: /\b\d*999px\b/,
    fade: /\b(?:120|140|160)ms\b|\b0?\.1[246]s\b/,
    focus:
      /(?<![-\w])outline(?:-width)?:[^;]*\b[\d.]+px\b[^;]*\bsolid\b|(?<![-\w])outline:\s*solid\s+[\d.]+px/,
  }
  const comments = /\/\*[\s\S]*?\*\//g
  const definition = /^\s*--desktop-(?:fast|medium|radius-pill):[^;]*;/gm
  for (const path of sheets(root)) {
    let source = readFileSync(path, "utf8").replace(comments, "")
    if (path === join(root, "styles.css")) source = source.replace(definition, "")
    for (const [name, literal] of Object.entries(literals))
      expect(source, `${relative(root, path)}: ${name}`).not.toMatch(literal)
  }
})

it("defines every token the menus, the pickers and the portalled dialogs read on :root, because they sit outside every surface", () => {
  const comments = /\/\*[\s\S]*?\*\//g
  const defined = (source: string) =>
    new Set([...source.matchAll(/(--desktop-[\w-]+)\s*:/g)].map((match) => match[1]))
  const rules = (source: string) =>
    [...source.replace(comments, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
      selector: match[1],
      body: match[2],
    }))
  const scope = styles.match(/:root,\s*\[data-surface\]\s*\{([^}]*)\}/)?.[1] ?? ""
  const onRoot = defined(scope)
  expect(onRoot.size).toBeGreaterThan(0)
  const menu = readFileSync(new URL("./ui/menu/menu.css", import.meta.url), "utf8")
  const issues = readFileSync(new URL("./issues/ui/issues.css", import.meta.url), "utf8")
  const dialogs = [
    "./devices/ui/allow-phone-dialog.css",
    "./ui/dialog-alert.css",
    "./ui/icon-button.css",
    "./browser/address-bar.css",
    "./workspace/ui/link-preview/link-preview.css",
    "./github-issues/ui/github-issues.css",
  ].map((path) => readFileSync(new URL(path, import.meta.url), "utf8"))
  const portalled = [
    ...rules(menu),
    ...dialogs.flatMap(rules),
    ...rules(styles).filter(({ selector }) => /\.desktop-popover/.test(selector)),
    ...rules(issues).filter(
      ({ selector }) => !/\.issues-(?:view|panes|back|inset)\b/.test(selector),
    ),
  ]
  const own = new Set(portalled.flatMap(({ body }) => [...defined(body)]))
  const read = new Set<string>()
  for (const { body } of portalled)
    for (const [, token] of body.matchAll(/var\((--desktop-[\w-]+)/g))
      if (!own.has(token) && !token.startsWith("--desktop-light-")) read.add(token)
  expect(read.size).toBeGreaterThan(0)
  for (const token of read) expect(onRoot, token).toContain(token)
  expect(scope).toMatch(/--nessa-viewer-top:\s*calc\(var\(--desktop-titlebar-height\)/)
})

it("draws every key cap with the kit's Kbd: no raw <kbd> outside Settings and onboarding", () => {
  const root = fileURLToPath(new URL(".", import.meta.url))
  const sources = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory())
        return path === join(root, "settings") ? [] : sources(path)
      return /\.tsx$/.test(name) && !/\.test\./.test(name) ? [path] : []
    })
  for (const path of sources(root))
    expect(readFileSync(path, "utf8"), relative(root, path)).not.toMatch(/<kbd[\s>]/)
})

it("says !important in the workspace's stylesheets only where a rule waits on its owner", () => {
  const root = fileURLToPath(new URL("./workspace", import.meta.url))
  const sheets = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) return sheets(path)
      return name.endsWith(".css") ? [path] : []
    })
  const counts = Object.fromEntries(
    sheets(root)
      .map((path) => [
        relative(root, path),
        (readFileSync(path, "utf8").match(/!important/g) ?? []).length,
      ])
      .filter(([, count]) => count !== 0),
  )
  expect(counts).toEqual({
    "ui/chrome/chrome.css": 5,
    "ui/overview/overview.css": 7,
    "ui/source-list/source-list.css": 6,
    "ui/transcript/approval-card.css": 1,
  })
})

it("judges a short home by the room below the title row, not the pane's box", () => {
  const panes = readFileSync(
    new URL("./workspace/ui/panes/panes.css", import.meta.url),
    "utf8",
  )
  const bodyRule = panes.indexOf("container: workspace-pane-body / size")
  const body = panes
    .slice(
      panes.lastIndexOf(".workspace-pane-body:has(> .workspace-pane-home) {", bodyRule),
    )
    .split("}")[0]
  expect(body).toContain("container: workspace-pane-body / size")
  const home = readFileSync(
    new URL("./workspace/ui/panes/conversation.css", import.meta.url),
    "utf8",
  )
  expect(home).toContain(
    "@container workspace-pane-body (width < 640px) or (height < 640px)",
  )
  expect(home).not.toContain("@container workspace-pane (width < 640px)")
})

it("quiets a short pane's composer at the height the pane limits name", () => {
  const sheet = readFileSync(
    new URL("./workspace/ui/panes/conversation.css", import.meta.url),
    "utf8",
  )
  expect(sheet).toContain(
    `@container workspace-pane (max-height: ${paneLimits.quietComposerBelow - 1}px)`,
  )
})

it("sizes every sidebar's row from the one row, never a length of its own", () => {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8")
  for (const name of ["height", "pad", "gap", "icon", "text", "label-text"])
    expect(styles, name).toMatch(new RegExp(`\\n  --desktop-row-${name}: [^;]+;`))
  const rule = (sheet: string, selector: string) => {
    const start = sheet.indexOf(selector)
    expect(start, selector).toBeGreaterThanOrEqual(0)
    return sheet.slice(start, sheet.indexOf("}", start))
  }
  const sourceList = read("./workspace/ui/source-list/source-list.css")
  const branch = read("./workspace/ui/source-list/channel-branch.css")
  const settings = read("./settings/ui/settings.css")
  const heights = [
    rule(
      sourceList,
      '.workspace-sidebar :where([data-slot="sidebar-menu-item-row"] > [data-size]) {',
    ),
    rule(sourceList, '.workspace-sidebar [data-slot="sidebar-menu-item-trailing"] {'),
    rule(sourceList, ".workspace-section-head {"),
    rule(sourceList, ".workspace-thread-row {"),
    rule(branch, ".workspace-disclosure {"),
    rule(branch, ".workspace-search-button {"),
    rule(settings, ".settings-nav-item {"),
  ]
  for (const body of heights) expect(body).toMatch(/height: var\(--desktop-row-height\);/)
  const icons = [
    rule(sourceList, ".workspace-row-icon svg {"),
    rule(branch, ".workspace-disclosure > svg {"),
    rule(branch, ".workspace-search-button > svg {"),
    rule(settings, ".settings-nav-icon {"),
  ]
  for (const body of icons) expect(body).toMatch(/width: var\(--desktop-row-icon\);/)
  const identity = read("./ui/identity.css")
  const kitRow = rule(
    sourceList,
    '.workspace-sidebar :where([data-slot="sidebar-menu-item-row"] > [data-size]) {',
  )
  const search = rule(branch, ".workspace-search-button {")
  for (const body of [kitRow, search]) {
    expect(body).toMatch(/gap: var\(--desktop-row-gap\);/)
    expect(body).toMatch(/padding: 0 var\(--desktop-row-pad\);/)
  }
  expect(search).toMatch(/font-size: var\(--desktop-row-text\);/)
  expect(rule(sourceList, ".workspace-thread-row {")).toMatch(
    /--list-row-gap: var\(--desktop-row-gap\);/,
  )
  expect(rule(sourceList, ".workspace-row-icon {\n  display: inline-flex;")).toMatch(
    /width: var\(--desktop-row-icon\);/,
  )
  expect(sourceList).toMatch(/font-size: var\(--desktop-row-label-text\) !important;/)
  expect(identity).toMatch(/font-size: var\(--desktop-row-text\);/)
  expect(rule(settings, ".settings-nav-item {")).toMatch(
    /font-size: var\(--desktop-row-text\);/,
  )
  expect(
    rule(
      branch,
      ".workspace-branch-sessions :is(.workspace-thread-row, .workspace-more) {",
    ),
  ).toMatch(/font-size: var\(--desktop-row-text\);/)
  expect(rule(sourceList, ".workspace-thread-row {")).toMatch(
    /padding: 0 var\(--desktop-row-pad\);/,
  )
  expect(sourceList).not.toMatch(/padding-right: calc\(\s*\d/)
  expect(
    sourceList.match(/var\(--desktop-row-pad\) \+ var\(--desktop-row-gap\) \+/g),
  ).toHaveLength(5)
  for (const sheet of [sourceList, branch])
    expect(sheet).toMatch(
      /left: calc\(var\(--desktop-row-pad\) \+ var\(--desktop-row-icon\) \/ 2 - /,
    )
  expect(rule(branch, "--workspace-disclosure-width:").replace(/\s+/g, " ")).toMatch(
    /var\(--desktop-row-icon\) \+ 2 \* \(var\(--desktop-row-pad\) - var\(--workspace-disclosure-inset\)\)/,
  )
  const label = rule(
    sourceList,
    '.workspace-sidebar [data-slot="sidebar-menu-item-content"],\n.workspace-sidebar [data-slot="sidebar-menu-item-label"],\n.workspace-sidebar [data-slot="sidebar-menu-item-description"] {',
  )
  expect(label).toMatch(/margin-inline: calc\(-1 \* var\(--row-label-bleed\)\);/)
  expect(label).toMatch(/padding-inline: var\(--row-label-bleed\);/)
  expect(rule(sourceList, ".workspace-sidebar-scroll {")).toMatch(
    /padding: 4px var\(--desktop-list-pad\) 12px;/,
  )
})

it("divides the host's room for the traffic lights by the page's zoom", () => {
  expect(styles).toMatch(
    /\[data-host="macos"\]\[data-surface="window"\] \{[^}]*--desktop-window-controls-inset: calc\(79px \/ var\(--desktop-zoom, 1\)\);/,
  )
})

const covers: Record<string, string> = {
  settings: "settings",
  overview: "workspace-overview-layer",
  "place-view": "place-view",
  connecting: "connecting-splash",
  "browser-page": "workspace-browser-cover",
  "left-page": "workspace-browser-cover",
  "artifact-rail": "artifact-rail",
  "address-surface": "browser-address-surface",
  "park-menu": "project-park-menu",
  "pointed-card": "pointed-card",
}

it("names every cover the window draws, so each is held to the rule below", () => {
  const desktop = fileURLToPath(new URL(".", import.meta.url))
  const walk = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) return walk(path)
      return /(?<!\.test)\.tsx$/.test(name) ? [path] : []
    })
  const drawn = walk(desktop).flatMap((path) => {
    const source = readFileSync(path, "utf8")
    return [
      ...[...source.matchAll(/data-cover="([^"]+)"/g)].map((match) => match[1]),
      ...[...source.matchAll(/\[coverAttribute\]:[^"]*"([^"]+)"/g)].map(
        (match) => match[1],
      ),
    ]
  })
  expect(new Set(drawn)).toEqual(new Set(Object.keys(covers)))
})

it("draws every cover opaque from its first frame: nothing on the cover itself fades or slides it in", () => {
  const desktop = fileURLToPath(new URL(".", import.meta.url))
  const sheets = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) return sheets(path)
      return name.endsWith(".css") ? [path] : []
    })
  const comments = /\/\*[\s\S]*?\*\//g
  const broken: string[] = []
  for (const path of sheets(desktop)) {
    const source = readFileSync(path, "utf8").replace(comments, "")
    for (const [, selectors, body] of source.matchAll(/([^{}@]+)\{([^{}]*)\}/g)) {
      for (const cover of Object.values(covers)) {
        const subject = selectors
          .split(",")
          .map(
            (selector) =>
              selector
                .trim()
                .split(/\s+|>|~|\+/)
                .at(-1) ?? "",
          )
          .find((last) => new RegExp(`\\.${cover}(?![\\w-])`).test(last))
        if (!subject) continue
        const leaving = subject.includes("[data-leaving]")
        const animates = /(?<![-\w])animation(?:-name)?\s*:(?!\s*none\b)/.test(body)
        const faded = /(?<![-\w])opacity\s*:\s*(0(?:\.\d+)?|\.\d+)\s*[;}]?/.exec(body)
        const at = `${relative(desktop, path)}: ${subject}`
        if (animates) broken.push(`${at} animates the cover itself`)
        if (faded && !leaving) broken.push(`${at} draws the cover at opacity ${faded[1]}`)
      }
    }
  }
  expect(broken).toEqual([])
})

it("lets no two features style the same bare class, since a lazy sheet stays once it has loaded", () => {
  const root = fileURLToPath(new URL("..", import.meta.url))
  const sheets = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) return sheets(path)
      return name.endsWith(".css") ? [path] : []
    })
  const featureOf = (path: string) => {
    const parts = relative(root, path).split(/[\\/]/)
    return parts.slice(0, parts[0] === "desktop" ? 2 : 1).join("/")
  }
  const owners = new Map<string, Set<string>>()
  for (const path of sheets(root)) {
    const sheet = readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "")
    for (const [, selectors] of sheet.matchAll(/([^{};]+)\{/g))
      for (const selector of selectors.split(/,(?![^(]*\))/)) {
        const name = /^\s*\.([\w-]+)\s*$/.exec(selector)?.[1]
        if (name === undefined) continue
        owners.set(name, (owners.get(name) ?? new Set()).add(featureOf(path)))
      }
  }
  expect(owners.get("service-status-mark")).toEqual(new Set(["desktop/services"]))
  const shared = [...owners].filter(([, features]) => features.size > 1)
  expect(
    shared.map(([name, features]) => `${name}: ${[...features].join(", ")}`),
  ).toEqual([])
})
