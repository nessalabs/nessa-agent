#!/usr/bin/env node
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { pathToFileURL } from "node:url"
import { parseArgs } from "node:util"
import { chromium, webkit, type Browser, type Page } from "playwright"
import { repoRoot } from "../src/capabilities.ts"
import { systemProcesses } from "../src/process.ts"
import {
  collectCrumbs,
  collectFilledCode,
  collectRows,
  collectTiles,
  screenFindings,
  screensFor,
  type CoherenceScreen,
  type MeasuredCrumb,
  type MeasuredRow,
} from "./coherence-measure.ts"

const HOVERED = 4

type CliOptions = {
  readonly shots?: string
  readonly screens?: string
  readonly page?: string
  readonly ready?: string
  readonly scope?: string
  readonly themes?: string
  readonly base?: string
  readonly url?: string
  readonly engine?: string
  readonly channel?: string
  readonly help?: boolean
}

async function loadRegistry(): Promise<{
  readonly screens: readonly CoherenceScreen[]
  readonly isUiSource: (path: string) => boolean
}> {
  const uiSourcesModule = (await import(
    pathToFileURL(join(repoRoot, "scripts/visual-review/ui-sources.mjs")).href
  )) as { readonly isUiSource: (path: string) => boolean }
  const screensModule = (await import(
    pathToFileURL(
      join(repoRoot, "verification/eval/desktop/coherence-helpers/coherence-screens.mjs"),
    ).href
  )) as { readonly screens: readonly CoherenceScreen[] }
  return {
    screens: screensModule.screens,
    isUiSource: uiSourcesModule.isUiSource,
  }
}

function usage(screens: readonly CoherenceScreen[]): string {
  return [
    "Usage: node verification/eval/desktop/coherence.ts --shots <dir> [--screens a,b | --page <path> [--ready <selector>]] [--themes dark,light] [--base <ref>] [--url <url>] [--engine chromium|webkit] [--channel chrome|bundled]",
    "",
    `Screens: ${screens.map((screen) => screen.name).join(" ")}`,
  ].join("\n")
}

function gitRun(args: readonly string[]): string | undefined {
  const env: Record<string, string> = {}
  for (const [key, value] of Object.entries(process.env)) {
    if (value !== undefined) env[key] = value
  }
  const result = systemProcesses().run("git", args, env, `eval-coherence-${process.pid}`)
  return result.status === 0 ? result.stdout : undefined
}

function resolveBase(requested?: string): string | undefined {
  if (requested) return gitRun(["merge-base", "HEAD", requested])?.trim() || undefined
  for (const ref of ["origin/main", "main"]) {
    const found = gitRun(["merge-base", "HEAD", ref])?.trim()
    if (found) return found
  }
  return undefined
}

function changedFilesSince(base: string): readonly string[] {
  const diff =
    gitRun(["diff", "--name-only", "--diff-filter=ACMRTUXB", `${base}...HEAD`]) ?? ""
  const working = gitRun(["diff", "--name-only", "--diff-filter=ACMRTUXB"]) ?? ""
  const staged =
    gitRun(["diff", "--cached", "--name-only", "--diff-filter=ACMRTUXB"]) ?? ""
  const untracked = gitRun(["ls-files", "--others", "--exclude-standard"]) ?? ""
  return [
    ...new Set(
      [diff, working, staged, untracked]
        .join("\n")
        .split("\n")
        .map((line) => line.trim())
        .filter((line) => line.length > 0),
    ),
  ]
}

function pickScreens(
  options: CliOptions,
  screens: readonly CoherenceScreen[],
  isUiSource: (path: string) => boolean,
): {
  readonly chosen: readonly CoherenceScreen[]
  readonly unshown: readonly string[]
} {
  if (options.page) {
    return {
      chosen: [
        {
          name: "page",
          page: options.page,
          ready: options.ready ?? "body",
          size: { width: 1440, height: 900 },
        },
      ],
      unshown: [],
    }
  }
  if (options.screens) {
    const names = options.screens.split(",").filter((name) => name.length > 0)
    const unknown = names.filter(
      (name) => !screens.some((screen) => screen.name === name),
    )
    if (unknown.length > 0) {
      throw new Error(`--screens: no screen named ${unknown.join(", ")}`)
    }
    return {
      chosen: screens.filter((screen) => names.includes(screen.name)),
      unshown: [],
    }
  }
  const base = resolveBase(options.base)
  if (!base) {
    throw new Error(
      `no merge base with ${options.base ?? "origin/main or main"}: name one with --base`,
    )
  }
  const found = screensFor(changedFilesSince(base), screens, isUiSource)
  if (found.screens.length === 0 && found.unshown.length === 0) {
    throw new Error("the branch changes no UI source: name screens with --screens")
  }
  return { chosen: found.screens, unshown: found.unshown }
}

async function waitForFrames(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      }),
  )
}

async function measureRows(
  page: Page,
  scope: string | undefined,
): Promise<{
  readonly rest: readonly MeasuredRow[]
  readonly hovered: readonly MeasuredRow[]
  readonly tiles: readonly MeasuredRow[]
  readonly crumbs: readonly MeasuredCrumb[]
  readonly code: readonly string[]
}> {
  const rest = await page.evaluate(collectRows, { scope: scope ?? null })
  const tiles = await page.evaluate(collectTiles, { scope: scope ?? null })
  const crumbs = await page.evaluate(collectCrumbs, { scope: scope ?? null })
  const code = await page.evaluate(collectFilledCode, { scope: scope ?? null })
  const hovered: MeasuredRow[] = []
  for (const row of rest.slice(0, HOVERED)) {
    await page
      .locator(`[data-coherence-row="${row.key}"]`)
      .hover({ timeout: 2_000 })
      .catch(() => {})
    await waitForFrames(page)
    const now = await page.evaluate(collectRows, { scope: scope ?? null, kept: true })
    const same = now.find((each) => each.key === row.key)
    if (same) hovered.push(same)
  }
  return { rest, hovered, tiles, crumbs, code }
}

async function launchBrowser(engine: string, channel?: string): Promise<Browser> {
  if (engine === "webkit") return webkit.launch({ headless: true })
  if (channel === "chrome") {
    try {
      return await chromium.launch({ headless: true, channel: "chrome" })
    } catch {
      return chromium.launch({ headless: true })
    }
  }
  return chromium.launch({ headless: true })
}

async function main(): Promise<void> {
  const rawArgs = process.argv.slice(2)
  const args = rawArgs[0] === "--" ? rawArgs.slice(1) : rawArgs
  const parsed = parseArgs({
    args,
    options: {
      shots: { type: "string" },
      screens: { type: "string" },
      page: { type: "string" },
      ready: { type: "string" },
      scope: { type: "string" },
      themes: { type: "string" },
      base: { type: "string" },
      url: { type: "string" },
      engine: { type: "string" },
      channel: { type: "string" },
      help: { type: "boolean", short: "h" },
    },
    allowPositionals: false,
  })
  const options = parsed.values as CliOptions
  const { screens, isUiSource } = await loadRegistry()
  if (options.help) {
    process.stdout.write(`${usage(screens)}\n`)
    return
  }
  if (!options.shots) {
    process.stderr.write(`--shots <dir> is required\n${usage(screens)}\n`)
    process.exitCode = 2
    return
  }
  mkdirSync(options.shots, { recursive: true })
  const baseUrl = options.url ?? "http://127.0.0.1:1438"
  const themes = (options.themes ?? "dark,light")
    .split(",")
    .filter((theme) => theme.length > 0)
  const engines = (options.engine ?? "chromium")
    .split(",")
    .filter((engine) => engine.length > 0)
  const { chosen, unshown } = pickScreens(options, screens, isUiSource)
  const summary: {
    screens: {
      readonly screen: string
      readonly theme: string
      readonly shots: readonly string[]
      readonly rows: number
      readonly findings: readonly string[]
    }[]
    readonly unshown: readonly string[]
  } = { screens: [], unshown }
  let failed = unshown.length > 0

  for (const engine of engines) {
    const browser = await launchBrowser(engine, options.channel)
    try {
      for (const screen of chosen) {
        for (const [at, theme] of themes.entries()) {
          const context = await browser.newContext({
            viewport: screen.size,
            deviceScaleFactor: 2,
          })
          const page = await context.newPage()
          try {
            await page.goto(new URL(screen.page, baseUrl).href, {
              waitUntil: "domcontentloaded",
            })
            await page.locator(screen.ready).first().waitFor({ timeout: 20_000 })
            await page.evaluate(
              (dark) => document.documentElement.classList.toggle("dark", dark),
              theme === "dark",
            )
            await screen.open?.(page)
            await waitForFrames(page)
            const suffix = engines.length > 1 ? `${engine}-${theme}` : theme
            const shot = join(options.shots, `${screen.name}-${suffix}.png`)
            await page.screenshot({ path: shot })
            const measured = await measureRows(page, screen.scope ?? options.scope)
            const hover = join(options.shots, `${screen.name}-${suffix}-hover.png`)
            const first = measured.rest[0]
            if (first) {
              await page
                .locator(`[data-coherence-row="${first.key}"]`)
                .hover({ timeout: 2_000 })
                .catch(() => {})
              await waitForFrames(page)
            }
            await page.screenshot({ path: hover })
            const failures =
              at === 0
                ? [...screenFindings(measured), ...((await screen.check?.(page)) ?? [])]
                : []
            if (failures.length > 0) failed = true
            summary.screens.push({
              screen: screen.name,
              theme,
              shots: [shot, hover],
              rows: measured.rest.length,
              findings: failures,
            })
          } finally {
            await context.close()
          }
        }
      }
    } finally {
      await browser.close()
    }
  }

  writeFileSync(
    join(options.shots, "coherence.json"),
    `${JSON.stringify(summary, null, 2)}\n`,
  )
  if (unshown.length > 0) {
    process.stderr.write(
      `unshown UI files (add to coherence-screens.mjs or pass --page): ${unshown.join(", ")}\n`,
    )
  }
  if (failed) process.exitCode = 1
}

main().catch((error: unknown) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`)
  process.exitCode = 1
})
