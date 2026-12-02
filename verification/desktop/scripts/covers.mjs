#!/usr/bin/env node
/**
 * Covers: nothing a cover hides shows through it, on any frame
 * (`src/desktop/ui/cover.ts`, CODING_STANDARDS.md "Covers"). Each check runs
 * the see-through sampler (`lib/see-through.mjs`) over a person's action:
 *
 *   motion-switch   Settings › Appearance › Motion, from Reduced to Full and
 *                   on to Reduced and System: Settings stays opaque on every
 *                   frame, and no change starts an entrance on what is
 *                   already on screen.
 *   settings-open   ⌘, opens Settings opaque from its first frame, and the
 *                   back button leaves it.
 *   overview-fold   with the Agents overview up, ⌘B
 *                   folds and unfolds the sidebar: on every frame, what the
 *                   overview covers is under it.
 *   new-channel     the New channel flow, then ⌘B with it open: the same.
 *   place           nessa's mark opens Devices' page over the content, ⌘B
 *                   with it open, and the mark back to Tasks: the same.
 */
import { attempt, chosen } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import {
  motionSwitch,
  newChannelFold,
  overviewFold,
  placeFold,
  settingsOpen,
} from "./lib/see-through.mjs"

const checks = ["motion-switch", "settings-open", "overview-fold", "new-channel", "place"]

const meta = {
  name: "covers",
  summary: "no cover lets what it hides show through, on any frame",
  defaults: { engine: "chromium,webkit", layout: "columns,sidebar" },
  options: { only: { type: "string" } },
  help: `
Usage: node verification/desktop/scripts/covers.mjs [options]

  --only <names>  run only these checks (comma-separated)

Checks, per engine and layout:
  motion-switch   changing Settings › Appearance › Motion keeps Settings opaque
                  and replays no entrance
  settings-open   Settings opens opaque from its first frame
  overview-fold   ⌘B under the Agents overview shows nothing it covers
  new-channel     ⌘B under the New channel flow shows nothing it covers
  place           a place's page, and ⌘B under it, shows nothing it covers`,
}

const run = {
  "motion-switch": motionSwitch,
  "settings-open": settingsOpen,
  "overview-fold": overviewFold,
  "new-channel": newChannelFold,
  place: placeFold,
}

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    for (const layout of options.layouts)
      for (const name of chosen(options.only, checks, options.list)) {
        const opened = await openPage(browser, { url, layout })
        try {
          await attempt(rep, { engine, layout, name }, async () => ({
            failures: await run[name](opened.page),
          }))
        } finally {
          await opened.close()
        }
      }
  })
})
