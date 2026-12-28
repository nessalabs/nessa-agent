import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { waitFor, type AgentHandle, type PersonClient } from "../src/index.ts"
import { runTurn } from "./artifacts.ts"
import { makeChannel } from "./stores.ts"
import { newChat } from "../src/client-steps.ts"

export interface LivePage {
  readonly key: string
  readonly url: string
  readonly loads: number
  readonly bounds: { left: number; top: number; width: number; height: number } | null
}

type Pages = { live: Record<string, LivePage>; closed: string[]; yielded: string[] }

export async function installLivePages(page: Page): Promise<void> {
  await page.evaluate(() => {
    type Action = {
      kind: string
      url?: string
      bounds?: LivePage["bounds"]
      id?: number
      act?: Action
    }
    const pages: Pages = { live: {}, closed: [], yielded: [] }
    const drawn = new Map<string, HTMLElement>()
    const win = window as unknown as Record<string, unknown>
    win.__livePages = pages
    const draw = ({ key, url, bounds }: LivePage) => {
      const view = drawn.get(key) ?? document.createElement("div")
      drawn.set(key, view)
      view.dataset.livePage = url
      view.textContent = `Live page: ${url}`
      Object.assign(view.style, {
        position: "fixed",
        zIndex: "2147483647",
        pointerEvents: "none",
        padding: "24px",
        boxSizing: "border-box",
        font: "16px system-ui",
        background: "#fff",
        color: "#111",
        display: bounds ? "block" : "none",
        left: `${bounds?.left ?? 0}px`,
        top: `${bounds?.top ?? 0}px`,
        width: `${bounds?.width ?? 0}px`,
        height: `${bounds?.height ?? 0}px`,
      })
      if (!view.isConnected) document.body.append(view)
    }
    const windows = new Map<string, number[]>()
    const sizes = new Map<string, readonly [number, number] | null>()
    const announce = (key: string) =>
      (win.__fakeHostEmit as (event: string, data: unknown) => void)(
        "nessa://browser-popup",
        {
          key,
          open: (windows.get(key) ?? []).map((id) => ({
            id,
            size: sizes.get(`${key}#${id}`) ?? null,
          })),
        },
      )
    const drop = (key: string) => {
      delete pages.live[key]
      drawn.get(key)?.remove()
      drawn.delete(key)
    }
    let opened = 0
    win.__openWindow = (
      key: string,
      url: string,
      size: readonly [number, number] | null,
    ) => {
      const id = ++opened
      const name = `${key}#${id}`
      sizes.set(name, size)
      windows.set(key, [...(windows.get(key) ?? []), id])
      pages.live[name] = { key: name, url, loads: 1, bounds: null }
      draw(pages.live[name])
      announce(key)
      return name
    }
    const fake = (key: string, action: Action): Promise<unknown> => {
      if (action.kind === "popup" && action.act) {
        const name = `${key}#${action.id}`
        if (!pages.live[name]) return Promise.resolve(null)
        const done = fake(name, action.act)
        if (action.act.kind === "close") {
          windows.set(
            key,
            (windows.get(key) ?? []).filter((id) => id !== action.id),
          )
          announce(key)
        }
        return done
      }
      if (action.kind === "yield") {
        pages.yielded.push(key)
        return Promise.resolve(null)
      }
      if (action.kind === "close") {
        pages.closed.push(key)
        drop(key)
        for (const id of windows.get(key) ?? []) drop(`${key}#${id}`)
        windows.delete(key)
        return Promise.resolve(null)
      }
      const was = pages.live[key] ?? { key, url: "", loads: 0, bounds: null }
      const loads =
        was.loads + (["show", "navigate", "reload"].includes(action.kind) ? 1 : 0)
      const url =
        action.kind === "show" || action.kind === "navigate"
          ? new URL(action.url ?? "").href
          : was.url
      if (!url) return Promise.resolve(null)
      const bounds =
        action.kind === "show" || action.kind === "place"
          ? (action.bounds ?? null)
          : was.bounds
      pages.live[key] = { key, url, loads, bounds }
      draw(pages.live[key])
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: `Page on ${new URL(url).hostname}`,
        color: null,
        audible: false,
        snapshot:
          action.kind === "snapshot"
            ? "data:image/gif;base64,R0lGODlhAQABAIAAAP///wAAACH5BAAAAAAALAAAAAABAAEAAAICRAEAOw=="
            : null,
        canGoBack: false,
        canGoForward: false,
      })
    }
    win.__fakeBrowser = fake
  })
}

export const openWindowInPage = (
  page: Page,
  key: string,
  url: string,
  size: readonly [number, number] | null,
): Promise<string> =>
  page.evaluate(
    ([opener, address, asked]) =>
      (
        window as unknown as {
          __openWindow: (
            key: string,
            url: string,
            size: readonly [number, number] | null,
          ) => string
        }
      ).__openWindow(opener, address, asked),
    [key, url, size] as const,
  )

export const livePages = (page: Page): Promise<readonly LivePage[]> =>
  page.evaluate(() =>
    Object.values((window as unknown as { __livePages: Pages }).__livePages.live),
  )

export async function shownPage(
  page: Page,
  url: string,
  abort: AbortSignal,
): Promise<LivePage> {
  const all = await waitFor(
    () => livePages(page),
    (each) => each.some((one) => one.url === url && one.bounds !== null),
    abort,
    `the page ${url} to be drawn`,
  )
  const found = all.find((one) => one.url === url)
  if (!found) throw new Error(`${url} was drawn and is gone`)
  return found
}

export async function noLivePages(page: Page, abort: AbortSignal): Promise<void> {
  await waitFor(
    () => livePages(page),
    (each) => each.length === 0,
    abort,
    "every page to be closed",
  )
}

export async function projectChatInWindow(
  page: Page,
  owner: PersonClient,
  agent: AgentHandle,
  reply: string,
  abort: AbortSignal,
): Promise<void> {
  const named = randomUUID()
  const channelId = await makeChannel(owner, named)
  const { sessionId: conversationId } = await newChat(owner, {
    sessionId: randomUUID(),
    requestId: randomUUID(),
    agent: agent.kind,
    projectId: channelId,
  })
  await runTurn(owner, agent, conversationId, "Where is it written?", [], reply, abort)
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.reload()
  await installLivePages(page)
  await page
    .locator(".issues-side")
    .getByText(`Channel ${named.slice(0, 8)}`, { exact: true })
    .first()
    .click()
  await page.locator(".issues-add").first().click()
  await page.getByRole("button", { name: "Chats", exact: true }).click()
  await page.locator(".project-chats").getByText("Where is it written?").first().click()
  await page
    .locator(".project-peek")
    .getByRole("button", { name: "Open as a tab" })
    .click()
  await page
    .locator('.project-tab-body > .project-chat [data-role="agent"]')
    .first()
    .waitFor()
}

export const stripTabs = (page: Page): Promise<readonly string[]> =>
  page
    .locator('.project-tabs [role="tab"]')
    .evaluateAll((tabs) => tabs.map((tab) => tab.getAttribute("data-tab") ?? ""))

export const emit = (page: Page, event: string, payload: unknown): Promise<void> =>
  page.evaluate(
    ([name, data]) => {
      const host = window as unknown as {
        __fakeHostEmit: (event: string, data: unknown) => void
      }
      host.__fakeHostEmit(name, data)
    },
    [event, payload] as const,
  )

export const clickLinkInPage = (page: Page, key: string, url: string): Promise<void> =>
  emit(page, "nessa://browser-open-tab", { key, url, private: false, preview: true })

export const yieldedPages = (page: Page): Promise<readonly string[]> =>
  page.evaluate(() => (window as unknown as { __livePages: Pages }).__livePages.yielded)

export const pressInPage = (page: Page, key: string): Promise<void> =>
  emit(page, "nessa://browser-input", { key, press: null })

export const keyInPage = async (
  page: Page,
  key: string,
  code: "Escape" | "Enter",
): Promise<void> => {
  const mac = await page.evaluate(() => /Mac/.test(navigator.userAgent))
  const command = code === "Enter"
  await emit(page, "nessa://browser-input", {
    key,
    press: {
      code,
      metaKey: command && mac,
      ctrlKey: command && !mac,
      shiftKey: false,
      altKey: false,
    },
  })
}
