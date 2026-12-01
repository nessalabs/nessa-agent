#!/usr/bin/env node
/**
 * Smoke: the page loads in each layout, a new session sends, a split opens
 * a pane, an empty draft is not listed, Settings opens, shows Advanced ›
 * Experimental, and closes, the Agents overview is offered on a fresh
 * profile and opens and is left — and no console or page error is raised
 * along the way (the known favicon 404 aside).
 */
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import {
  composerControls,
  content,
  css,
  keys,
  names,
  selectorFor,
} from "./lib/selectors.mjs"
import { settingsTabFailures } from "./lib/settings-tabs.mjs"
import {
  contentIs,
  focusComposer,
  leaveSettings,
  paneCount,
  paneCountIs,
  settled,
  state,
  until,
} from "./lib/workspace.mjs"

const meta = {
  name: "smoke",
  summary: "load both layouts, send, split, Settings, overview; no console errors",
  defaults: { engine: "chromium,webkit" },
  help: `
Usage: node verification/desktop/scripts/smoke.mjs [options]

Checks, per engine and layout:
  loads            the page renders panes
  ambient-grain    a decoded 160px PNG tile, repeated at 0.06 opacity with normal blend
  draft-unlisted   ⌘N adds no row to the lists until something is sent
  send             a message typed in a new session appears in its transcript
  send-attachment  an attachment-only Send clears whitespace from the selected draft
  split            ⇧⌘N (new session beside) adds a pane
  settings         ⌘, opens Settings; Advanced shows its catalogue's tabs and preview
                   switches; its Back button closes it and the panes return
  overview         on a fresh profile the sidebar offers "Agents"; ⇧⌘A shows the
                   overview and the keyboard lands on its row; Escape returns to the
                   panes (focus.mjs covers Escape before it lands)
  console          no console.error / pageerror / failed request (favicon 404 ignored)`,
}

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    for (const layout of options.layouts) {
      const base = { engine, layout }
      let opened
      const loaded = await attempt(rep, { ...base, name: "loads" }, async () => {
        opened = await openPage(browser, { url, layout })
        await need(opened.page, css.pane, "a pane")
        return { panes: await paneCount(opened.page) }
      })
      if (!loaded.ok) {
        await opened?.close()
        continue
      }
      const { page } = opened
      const rows = () => page.locator(css.sessionRow).count()

      await attempt(rep, { ...base, name: "ambient-grain" }, async () => {
        await need(page, css.ambientGrain, "the ambient grain")
        const grain = await page.evaluate(async (selector) => {
          const style = getComputedStyle(document.querySelector(selector))
          const url = /^url\("(.*)"\)$/.exec(style.backgroundImage)?.[1]
          if (!url) return { failures: ["grain has no image URL"] }
          const response = await fetch(url)
          const blob = await response.blob()
          const image = new Image()
          image.src = url
          await image.decode()
          return {
            type: blob.type,
            width: image.naturalWidth,
            height: image.naturalHeight,
            opacity: style.opacity,
            blend: style.mixBlendMode,
            repeat: style.backgroundRepeat,
          }
        }, css.ambientGrain)
        if (grain.failures) return grain
        const failures = []
        if (grain.type !== "image/png")
          failures.push(`grain type ${grain.type}, expected baked image/png (#370)`)
        if (grain.width !== 160 || grain.height !== 160)
          failures.push(`grain tile ${grain.width}×${grain.height}, expected 160×160`)
        if (
          grain.opacity !== "0.06" ||
          grain.blend !== "normal" ||
          grain.repeat !== "repeat"
        )
          failures.push(`grain layer changed: ${JSON.stringify(grain)}`)
        return { ...grain, failures }
      })

      await attempt(rep, { ...base, name: "draft-unlisted" }, async () => {
        const before = await rows()
        await page.keyboard.press(keys.newSession)
        await settled(page)
        const after = await rows()
        return {
          rows: { before, after },
          failures:
            after > before
              ? [`an empty draft was listed (${before} → ${after} rows)`]
              : [],
        }
      })

      await attempt(rep, { ...base, name: "send" }, async () => {
        const words = `smoke ${Date.now().toString(36)}`
        const composer = `${css.focusedPane} ${css.field}`
        await need(page, composer, "the focused pane's composer")
        await page.locator(composer).click()
        await page.keyboard.type(words, { delay: 10 })
        await page.keyboard.press(keys.enter)
        const shown = await until(
          page,
          ([pane, text]) =>
            [...document.querySelectorAll(pane)].some((p) =>
              p.textContent.includes(text),
            ),
          [css.pane, words],
        )
        return {
          failures: shown ? [] : [`"${words}" did not appear in any pane after Enter`],
        }
      })

      await attempt(rep, { ...base, name: "send-attachment" }, async () => {
        await page.keyboard.press(keys.newSession)
        const pane = page.locator(css.focusedPane)
        const field = pane.locator(css.field)
        const send = pane.getByRole(...composerControls.send)
        const tiles = pane.locator(composerControls.attachment)
        const file = "smoke-attachment.txt"
        await field.fill("   ")
        const before = (await field.inputValue()).length
        const emptyDisabled = await send.isDisabled()
        const [chooser] = await Promise.all([
          page.waitForEvent("filechooser", { timeout: 5000 }),
          pane.getByRole(...composerControls.attachFiles).click(),
        ])
        await chooser.setFiles({
          name: file,
          mimeType: "text/plain",
          buffer: Buffer.from(file),
        })
        await tiles.getByText(file, { exact: true }).waitFor()
        await send.click()
        const title = pane.locator(css.conversationTitle).filter({ hasText: file })
        await title.waitFor({ timeout: 5000 })
        const after = (await field.inputValue()).length
        const remaining = await tiles.count()
        const started = await title.count()
        return {
          before,
          after,
          emptyDisabled,
          remaining,
          started,
          failures: [
            ...(before === 3 && emptyDisabled
              ? []
              : ["whitespace alone was not an unsendable draft"]),
            ...(after === 0
              ? []
              : [`Send kept ${after} whitespace characters in the draft`]),
            ...(remaining === 0 && started === 1
              ? []
              : [
                  `attachment count in composer: ${remaining}, new conversation titles: ${started}`,
                ]),
          ],
        }
      })

      await attempt(rep, { ...base, name: "split" }, async () => {
        const before = await paneCount(page)
        await page.keyboard.press(keys.newSessionBeside)
        await paneCountIs(page, before + 1)
        const after = await paneCount(page)
        return {
          panes: { before, after },
          failures:
            after === before + 1
              ? []
              : [`expected ${before + 1} panes after ⇧⌘N, found ${after}`],
        }
      })

      await attempt(rep, { ...base, name: "settings" }, async () => {
        const failures = []
        await page.keyboard.press(keys.settings)
        const shown = await page
          .locator(css.settings)
          .first()
          .waitFor({ state: "visible", timeout: 3000 })
          .then(() => true)
          .catch(() => false)
        if (!shown) failures.push(`Settings (${css.settings}) not visible after ⌘,`)
        // Advanced › Experimental: the home of previews, each a switch — the
        // subagents preview (on unless turned off) and the side rail (off until
        // turned on). The catalogue owns which tabs are offered. Its
        // title-only masthead has no subtitle.
        await page.locator(css.settingsCategory, { hasText: "Advanced" }).click()
        await page
          .locator(css.settingsHeading, { hasText: "Advanced" })
          .waitFor({ state: "visible", timeout: 3000 })
          .catch(() =>
            failures.push("Advanced's page did not open from its sidebar entry"),
          )
        // It opens on Mode. This window is in Advanced mode (`lib/browser.mjs`),
        // so its switch is on and the features to choose are listed under it.
        const modeSwitch = page.locator(
          `${selectorFor.settingRow("advanced-mode")} [role="switch"]`,
        )
        if ((await modeSwitch.getAttribute("aria-checked").catch(() => null)) !== "true")
          failures.push("Advanced › Mode does not show Advanced mode on")
        if ((await page.locator(`${css.settingsPanel} [data-feature]`).count()) === 0)
          failures.push("Advanced mode lists no features to choose")
        await page.locator(css.settingsTab, { hasText: "Experimental" }).click()
        const advanced = await page.evaluate(
          ({ tab, panel, control, masthead, heading }) => {
            const page = document.querySelector(panel)
            const head = document.querySelector(masthead)
            const remaining = head?.cloneNode(true)
            remaining
              ?.querySelectorAll(`${heading}, ${tab}`)
              .forEach((allowed) => allowed.remove())
            return {
              tabs: [...document.querySelectorAll(tab)].map((each) => each.innerText),
              titles: [...(head?.querySelectorAll(heading) ?? [])].map((each) =>
                each.textContent?.trim(),
              ),
              extraCopy: remaining?.textContent?.trim() ?? "",
              text: page?.textContent ?? "",
              controls: page?.querySelectorAll(control).length ?? -1,
              offered: [...(page?.querySelectorAll('[role="switch"]') ?? [])].map(
                (each) => each.getAttribute("aria-checked"),
              ),
            }
          },
          {
            tab: css.settingsTab,
            panel: css.settingsPanel,
            control: css.control,
            masthead: css.settingsMasthead,
            heading: css.settingsHeading,
          },
        )
        failures.push(...settingsTabFailures("advanced", advanced.tabs))
        if (advanced.titles.length !== 1 || advanced.titles[0] !== "Advanced")
          failures.push("Advanced does not have its single catalogue title")
        if (advanced.extraCopy)
          failures.push(
            `Advanced's title-only masthead has extra copy: ${advanced.extraCopy}`,
          )
        for (const preview of ["Subagents", "Side rail"])
          if (!advanced.text.includes(preview))
            failures.push(`Experimental's page says "${advanced.text}", not ${preview}`)
        if (advanced.offered.join() !== "true,false")
          failures.push(
            `Experimental's switches are ${JSON.stringify(advanced.offered)}, expected subagents on, the side rail off`,
          )
        await page.locator(css.settingsTab, { hasText: names.setupTab }).click()
        const replay = page.getByRole("button", {
          name: names.replayOnboarding,
          exact: true,
        })
        // This fixture is a browser, with no native setup window. Native Replay
        // and its pending/refusal states are held by setup-tab.test.tsx.
        advanced.replayOffered = (await replay.count()) !== 0
        advanced.setupHint = await page
          .getByText(names.setupBrowserHint, { exact: true })
          .waitFor({ state: "visible", timeout: 3000 })
          .then(() => true)
          .catch(() => false)
        if (advanced.replayOffered || !advanced.setupHint)
          failures.push(
            "Advanced › Setup does not show its browser-only fallback without Replay",
          )
        await leaveSettings(page)
        const gone = await page
          .locator(css.settings)
          .first()
          .waitFor({ state: "hidden", timeout: 3000 })
          .then(() => true)
          .catch(() => false)
        if (!gone) failures.push("Settings still visible after its Back button")
        if (!(await paneCount(page))) failures.push("no panes after leaving Settings")
        return { advanced, failures }
      })

      await attempt(rep, { ...base, name: "overview" }, async () => {
        const failures = []
        // Nothing is stored about the overview (openPage seeds only the layout):
        // the sidebar offers it as it is.
        const entry = page.locator(css.overviewEntry)
        const offered = (await entry.count()) === 1 && (await entry.isVisible())
        if (!offered)
          failures.push(`the sidebar's Agents entry (${css.overviewEntry}) is not shown`)
        await focusComposer(page)
        await page.keyboard.press(keys.overview)
        await contentIs(page, content.overview)
        const open = await state(page)
        if (open.content !== content.overview)
          failures.push(
            `content is ${open.content} after ⇧⌘A, expected ${content.overview}`,
          )
        // Escape leaves whether or not the keyboard has landed yet; waiting
        // for it keeps this check about the overview opening and leaving.
        const landed = await until(
          page,
          (item) => document.activeElement?.closest(item) != null,
          css.overviewItem,
        )
        if (!landed)
          failures.push("the keyboard did not land on an overview row after ⇧⌘A")
        await page.keyboard.press(keys.escape)
        await contentIs(page, content.panes)
        const left = await state(page)
        if (left.content !== content.panes)
          failures.push(
            `content is ${left.content} after Escape, expected ${content.panes}`,
          )
        return { failures }
      })

      rep.add({
        ...base,
        name: "console",
      })
      await opened.close()
    }
  })
})
