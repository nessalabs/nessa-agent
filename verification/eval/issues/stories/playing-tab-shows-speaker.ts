import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_HOST_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_TAB,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-006",
    scenario: "playing-tab-shows-a-speaker",
    needs: WITH_HOST_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people, { host: "desktop" })
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Browser")

    await page.evaluate(() => {
      const pages = new Map<string, { url: string; audible: boolean }>()
      const hostOf = (url: string) => {
        try {
          return new URL(url).hostname
        } catch {
          return url
        }
      }
      const answer = (each: { url: string; audible: boolean }) => ({
        url: each.url,
        favicon: null,
        faviconSettled: true,
        title: each.url ? `Page at ${hostOf(each.url)}` : null,
        audible: each.audible,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
      })
      const win = window as unknown as Record<string, unknown>
      win.__fakeBrowserSet = (
        host: string,
        patch: { url?: string; audible?: boolean },
      ) => {
        for (const each of pages.values())
          if (hostOf(each.url) === host) Object.assign(each, patch)
      }
      win.__fakeBrowser = (key: string, action: { kind: string; url?: string }) => {
        const each = pages.get(key) ?? { url: "", audible: false }
        pages.set(key, each)
        if (action.kind === "show" || action.kind === "navigate")
          each.url = action.url ?? each.url
        if (action.kind === "close") {
          pages.delete(key)
          return Promise.resolve(null)
        }
        if (action.kind === "place") return Promise.resolve(null)
        return Promise.resolve(answer(each))
      }
    })

    const visit = async (address: string) => {
      await page.keyboard.press("ControlOrMeta+t")
      await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
      const field = page.locator(".project-new-tab-field input")
      await field.waitFor({ timeout: 5_000 })
      await field.fill(address)
      await page.getByRole("option", { name: new RegExp(`Open ${address}`) }).waitFor({
        timeout: 5_000,
      })
      await page.keyboard.press("Enter")
      return waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
    }

    const alpha = await visit("alpha.test")
    await visit("beta.test")

    await page.evaluate(() => {
      const set = (
        window as unknown as {
          __fakeBrowserSet: (
            host: string,
            patch: { url?: string; audible?: boolean },
          ) => void
        }
      ).__fakeBrowserSet
      set("alpha.test", { audible: true })
    })
    const alphaTab = page.locator(`${PROJECT_TAB}[data-tab="${alpha}"]`)
    await alphaTab.locator(".project-tab-sound").waitFor({ timeout: 5_000 })

    await page.evaluate(() => {
      const set = (
        window as unknown as {
          __fakeBrowserSet: (
            host: string,
            patch: { url?: string; audible?: boolean },
          ) => void
        }
      ).__fakeBrowserSet
      set("alpha.test", { url: "https://gamma.test/", audible: false })
    })
    await page.waitForFunction(
      (id) => {
        const tab = document.querySelector(`.project-tabs [role="tab"][data-tab="${id}"]`)
        return (
          tab?.querySelector(".project-tab-label")?.textContent ===
            "Page at gamma.test" && tab.querySelector(".project-tab-sound") === null
        )
      },
      alpha,
      { timeout: 5_000 },
    )
    assert.deepEqual(window.errors(), [])
  },
)
