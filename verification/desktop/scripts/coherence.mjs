#!/usr/bin/env node
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { changedPaths, gitBase, gitOutput } from "../../../scripts/check-changed.mjs"
import { openPage, waitUntilSettled, withEngines } from "./lib/browser.mjs"
import { attempt, CannotRun, UsageError } from "./lib/cli.mjs"
import { collectRows, screenFindings, screensFor } from "./lib/coherence.mjs"
import { screens } from "./lib/coherence-screens.mjs"
import { main } from "./lib/run.mjs"

const meta = {
  name: "coherence",
  summary:
    "screens a change touches, shot in each theme with a hovered row, and the rows on them measured for near-miss alignment, icons off the first line and actions outside the ⋯ menu",
  defaults: { engine: "chromium" },
  options: {
    screens: { type: "string" },
    page: { type: "string" },
    ready: { type: "string" },
    scope: { type: "string" },
    themes: { type: "string" },
    base: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/coherence.mjs --shots <dir> [--screens a,b | --page <path> [--ready <selector>]] [--themes dark,light] [--base <ref>]

With neither --screens nor --page, shoots the screens whose sources the
branch changes against --base (default: the merge base with origin/main).
A changed UI file no screen shows, a base with no merge base, or a branch
that changes no UI file is reported as not run: add its screen to
lib/coherence-screens.mjs, or shoot it with --page.

Writes <screen>-<theme>.png, <screen>-<theme>-hover.png and coherence.json
(screens, findings, files no screen shows) into --shots. Rows are measured
in the first theme only; the other themes' shots are for the reviewer to
look at. Each finding fails the check. The visual coherence review
(CODING_STANDARDS.md) reads them.

Screens: ${screens.map((screen) => screen.name).join(" ")}`,
}

const HOVERED = 4

function picked(options) {
  if (options.page)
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
  if (options.screens) {
    const names = options.screens.split(",")
    const unknown = names.filter(
      (name) => !screens.some((screen) => screen.name === name),
    )
    if (unknown.length)
      throw new UsageError(`--screens: no screen named ${unknown.join(", ")}`)
    return {
      chosen: screens.filter((screen) => names.includes(screen.name)),
      unshown: [],
    }
  }
  const base = options.base
    ? gitOutput(["merge-base", "HEAD", options.base])?.trim()
    : gitBase(gitOutput)
  if (!base)
    throw new CannotRun(
      `no merge base with ${options.base ?? "origin/main or main"}: name one with --base`,
    )
  const found = screensFor(changedPaths(gitOutput, base), screens)
  if (!found.screens.length && !found.unshown.length)
    throw new CannotRun("the branch changes no UI source: name screens with --screens")
  return { chosen: found.screens, unshown: found.unshown }
}

async function measure(page, scope) {
  const rest = await page.evaluate(collectRows, { scope: scope ?? null })
  const hovered = []
  for (const row of rest.slice(0, HOVERED)) {
    await page
      .locator(`[data-coherence-row="${row.key}"]`)
      .hover({ timeout: 2_000 })
      .catch(() => {})
    await page.waitForTimeout(250)
    const now = await page.evaluate(collectRows, { scope: scope ?? null, kept: true })
    const same = now.find((each) => each.key === row.key)
    if (same) hovered.push(same)
  }
  return { rest, hovered }
}

await main(meta, async ({ options, rep, url }) => {
  if (!options.shots) throw new UsageError("--shots <dir> is required")
  mkdirSync(options.shots, { recursive: true })
  const themes = (options.themes ?? "dark,light").split(",")
  const { chosen, unshown } = picked(options)
  const summary = { screens: [], unshown }
  if (unshown.length)
    await attempt(rep, { name: "unshown" }, async () => {
      throw new CannotRun(
        `no screen shows ${unshown.join(", ")}: add it to lib/coherence-screens.mjs or shoot it with --page`,
      )
    })
  await withEngines(options, rep, async (engine, browser) => {
    for (const screen of chosen)
      for (const [at, theme] of themes.entries())
        await attempt(rep, { engine, name: `${screen.name}-${theme}` }, async () => {
          const opened = await openPage(browser, {
            url: new URL(screen.page, url).href,
            readySelector: screen.ready,
            width: screen.size.width,
            height: screen.size.height,
            dsf: 2,
          })
          try {
            const page = opened.page
            await page.evaluate(
              (dark) => document.documentElement.classList.toggle("dark", dark),
              theme === "dark",
            )
            await screen.open?.(page)
            await waitUntilSettled(page)
            const shot = join(options.shots, `${screen.name}-${theme}.png`)
            await page.screenshot({ path: shot })
            const measured = await measure(page, screen.scope ?? options.scope)
            const hover = join(options.shots, `${screen.name}-${theme}-hover.png`)
            const first = measured.rest[0]
            if (first)
              await page
                .locator(`[data-coherence-row="${first.key}"]`)
                .hover({ timeout: 2_000 })
                .catch(() => {})
            await page.waitForTimeout(250)
            await page.screenshot({ path: hover })
            const failures =
              at === 0
                ? [...screenFindings(measured), ...((await screen.check?.(page)) ?? [])]
                : []
            summary.screens.push({
              screen: screen.name,
              theme,
              shots: [shot, hover],
              rows: measured.rest.length,
              findings: failures,
            })
            return { failures, measured: { rows: measured.rest.length, shot, hover } }
          } finally {
            await opened.close()
          }
        })
  })
  writeFileSync(
    join(options.shots, "coherence.json"),
    `${JSON.stringify(summary, null, 2)}\n`,
  )
})
