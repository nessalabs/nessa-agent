import assert from "node:assert/strict"
import type { Page } from "playwright"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_HOST_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_TAB,
  openBrowserAddress,
  openProject,
  openProjectTab,
} from "../window/projects.ts"

async function installFakeBrowser(page: Page): Promise<void> {
  await page.evaluate(() => {
    const pages = new Map<string, { url: string; audible: boolean }>()
    const shots: string[] = []
    const calls: Array<{ key: string; kind: string; full?: boolean; shown?: boolean }> =
      []
    const hostOf = (url: string) => {
      try {
        return new URL(url).hostname
      } catch {
        return url
      }
    }
    const picture = (url: string) => {
      const canvas = document.createElement("canvas")
      canvas.width = 480
      canvas.height = 300
      const pen = canvas.getContext("2d")
      if (pen) {
        pen.fillStyle = "#e0e8f8"
        pen.fillRect(0, 0, 480, 300)
        pen.fillStyle = "#1d3557"
        pen.fillText(hostOf(url), 32, 120)
      }
      return canvas.toDataURL("image/png")
    }
    const answer = (
      each: { url: string; audible: boolean },
      snapshot: string | null = null,
    ) => ({
      url: each.url,
      favicon: null,
      faviconSettled: true,
      title: each.url ? `Page at ${hostOf(each.url)}` : null,
      audible: each.audible,
      snapshot,
      canGoBack: false,
      canGoForward: false,
    })
    const win = window as unknown as Record<string, unknown>
    win.__fakeBrowserShots = shots
    win.__fakeBrowserCalls = calls
    win.__fakeBrowserSet = (host: string, patch: { url?: string; audible?: boolean }) => {
      for (const each of pages.values())
        if (hostOf(each.url) === host) Object.assign(each, patch)
    }
    win.__fakeBrowser = (
      key: string,
      action: { kind: string; url?: string; full?: boolean; bounds?: unknown },
    ) => {
      const each = pages.get(key) ?? { url: "", audible: false }
      pages.set(key, each)
      if (action.kind === "snapshot")
        calls.push({ key, kind: "snapshot", full: action.full === true })
      if (action.kind === "place")
        calls.push({ key, kind: "place", shown: action.bounds != null })
      switch (action.kind) {
        case "show":
        case "navigate":
          each.url = action.url ?? each.url
          return Promise.resolve(answer(each))
        case "snapshot":
          shots.push(each.url)
          return Promise.resolve(answer(each, picture(each.url)))
        case "close":
          pages.delete(key)
          return Promise.resolve(null)
        case "place":
          return Promise.resolve(null)
        default:
          return Promise.resolve(answer(each))
      }
    }
  })
}

export default story(
  {
    rule: "PROJ-006",
    scenario: "background-tab-shows-its-card",
    needs: WITH_HOST_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people, { host: "desktop" })
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Browser")
    await installFakeBrowser(page)

    const alpha = await openBrowserAddress(page, "alpha.test", abort)
    await page.waitForFunction(
      (host) =>
        (
          (window as unknown as { __fakeBrowserShots?: string[] }).__fakeBrowserShots ??
          []
        ).some((url) => url.includes(host)),
      "alpha.test",
      { timeout: 8_000 },
    )
    const beta = await openBrowserAddress(page, "beta.test", abort)
    assert.notEqual(beta, alpha)

    const alphaTab = page.locator(`${PROJECT_TAB}[data-tab="${alpha}"]`)
    await page.waitForFunction(
      (id) =>
        document.querySelector(
          `.project-tabs [role="tab"][data-tab="${id}"] .project-tab-label`,
        )?.textContent === "Page at alpha.test",
      alpha,
      { timeout: 5_000 },
    )

    const card = page.locator(".project-tab-card")
    await alphaTab.hover()
    await card.waitFor({ timeout: 3_000 })
    const shown = await card.evaluate((each) => ({
      title: each.querySelector(".project-tab-card-title")?.textContent ?? "",
      host: each.querySelector(".project-tab-card-host")?.textContent ?? "",
      picture: each.querySelector(".project-tab-card-picture")?.getAttribute("src") ?? "",
    }))
    assert.equal(shown.title, "Page at alpha.test")
    assert.ok(shown.host.includes("alpha.test"))
    assert.ok(shown.picture.startsWith("data:image/png"))
    // The page under the card is covered by a full-size picture taken now,
    // drawn before the native page is hidden, and the card shows only then.
    const cover = page.locator(
      ".workspace-browser:not([hidden]) .workspace-browser-cover[data-page-hidden]",
    )
    await cover.waitFor({ timeout: 3_000 })
    await page.waitForFunction(
      () => !document.documentElement.dataset.browserHolding,
      null,
      {
        timeout: 3_000,
      },
    )
    const covered = await page.evaluate(() => {
      const calls = (
        window as unknown as {
          __fakeBrowserCalls: Array<{
            key: string
            kind: string
            full?: boolean
            shown?: boolean
          }>
        }
      ).__fakeBrowserCalls
      const full = calls.findLastIndex((each) => each.kind === "snapshot" && each.full)
      const key = full >= 0 ? calls[full].key : ""
      const hide = calls.findLastIndex(
        (each) => each.key === key && each.kind === "place" && each.shown === false,
      )
      return { full, hide, calls: calls.length }
    })
    assert.ok(covered.full >= 0, "a full-size picture was asked for")
    assert.ok(
      covered.hide > covered.full,
      "the page was hidden only after its picture was taken",
    )
    assert.equal(await card.evaluate((each) => getComputedStyle(each).opacity), "1")

    // Leaving the tab shows the native page first, then drops the picture.
    const before = covered.calls
    await page.mouse.move(4, 400)
    await card.waitFor({ state: "detached", timeout: 3_000 })
    await page
      .locator(".workspace-browser:not([hidden]) .workspace-browser-cover")
      .waitFor({ state: "detached", timeout: 3_000 })
    const shownAgain = await page.evaluate((from) => {
      const calls = (
        window as unknown as {
          __fakeBrowserCalls: Array<{ kind: string; shown?: boolean }>
        }
      ).__fakeBrowserCalls
      return calls
        .slice(from)
        .some((each) => each.kind === "place" && each.shown === true)
    }, before)
    assert.ok(shownAgain, "the native page was placed again when the card went")
    await alphaTab.hover()
    await card.waitFor({ timeout: 3_000 })

    await alphaTab.locator(".project-tab-close").click()
    await card.waitFor({ state: "detached", timeout: 3_000 })
    assert.deepEqual(window.errors(), [])
  },
)
