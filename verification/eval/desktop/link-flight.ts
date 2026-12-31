import assert from "node:assert/strict"
import type { AgentHandle, PersonClient } from "../src/index.ts"
import { waitFor } from "../src/index.ts"
import type { Page } from "playwright"
import { installLivePages, livePages, noLivePages, shownPage } from "./linked-pages.ts"
import { createChatInWindow } from "./pages/workspace.ts"

const NOTES = "https://notes.test/read"
const NEAR_PX = 6

interface Frame {
  readonly stage: "out" | "back" | "still" | "none"
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
  readonly drawn: number
  readonly linkSeen: boolean
  readonly held: boolean
  readonly pressable: boolean
}

async function watchFrames(page: Page): Promise<() => Promise<readonly Frame[]>> {
  await page.evaluate(() => {
    const win = window as unknown as {
      __frames: Frame[]
      __watching: number
      __livePages: { live: Record<string, { bounds: unknown }> }
    }
    win.__frames = []
    const watching = (win.__watching = (win.__watching ?? 0) + 1)
    const look = () => {
      if (win.__watching !== watching) return
      const back = document.querySelector<HTMLElement>(
        '[data-link-flight] [data-slot="focus-view-surface"]',
      )
      const live = document.querySelector<HTMLElement>(
        '[data-link-preview] [data-slot="focus-view-surface"]',
      )
      const surface = back ?? live
      const box = surface?.getBoundingClientRect()
      const scale = surface && box ? box.width / surface.offsetWidth : 1
      const cut = surface
        ? /^inset\(0px 0px ([\d.]+)px/.exec(getComputedStyle(surface).clipPath)?.[1]
        : undefined
      win.__frames.push({
        stage: back
          ? "back"
          : live?.hasAttribute("data-page-flight")
            ? "out"
            : live
              ? "still"
              : "none",
        left: box?.left ?? 0,
        top: box?.top ?? 0,
        width: box?.width ?? 0,
        height: (box?.height ?? 0) - Number(cut ?? 0) * scale,
        drawn: Object.values(win.__livePages.live).filter((each) => each.bounds).length,
        linkSeen: !document.querySelector("[data-link-away]"),
        held: !!surface?.closest("[data-browser-held]"),
        pressable: !document
          .elementFromPoint(window.innerWidth / 2, window.innerHeight / 2)
          ?.closest("[data-link-flight]"),
      })
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })
  return () =>
    page.evaluate(() => {
      const win = window as unknown as { __frames: Frame[]; __watching: number }
      win.__watching++
      return win.__frames
    })
}

export async function flyBetweenLinkAndPage(
  page: Page,
  owner: PersonClient,
  agent: AgentHandle,
  abort: AbortSignal,
): Promise<void> {
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "columns"),
  )
  await page.reload()
  await installLivePages(page)
  await page.addStyleTag({
    content: `.link-preview.link-preview {
      --link-flight-out: 2s; --link-flight-back: 2s; --link-flight-wait: 10s;
    }`,
  })
  await createChatInWindow(page, owner, agent, "Where is it written?", NOTES, abort)
  const link = page.locator(`[data-role="agent"] a[href="${NOTES}"]`)
  const preview = page.locator("[data-link-preview]")
  const ghost = page.locator("[data-link-flight]")
  const settled = async () => {
    await preview.waitFor({ state: "detached" })
    await noLivePages(page, abort)
    await ghost.waitFor({ state: "detached" })
  }
  const from = await link.boundingBox()
  assert.ok(from)
  const near = (frame: Frame | undefined, why: string) => {
    assert.ok(frame, why)
    const gaps = [
      frame.left - from.x,
      frame.top - from.y,
      frame.width - from.width,
      frame.height - from.height,
    ]
    assert.ok(
      gaps.every((gap) => Math.abs(gap) <= NEAR_PX),
      `${why}: off by ${gaps.map((gap) => gap.toFixed(1)).join(", ")} px`,
    )
  }
  const wide = (await page.evaluate(() => window.innerWidth)) * 0.8

  await link.click()
  await shownPage(page, NOTES, abort)
  await page.keyboard.press("Escape")
  await settled()

  const opening = await watchFrames(page)
  await link.click()
  await shownPage(page, NOTES, abort)
  const opened = await opening()
  const out = opened.filter((frame) => frame.stage === "out")
  assert.ok(out.length > 2, `the pop-up grows over ${out.length} frames`)
  assert.ok(
    out[0] && out[0].width < wide / 2,
    `it starts small, at ${out[0]?.width.toFixed(0)} px wide`,
  )
  assert.ok(
    out.every((frame, at) => frame.width >= (out[at - 1]?.width ?? 0) - 0.5),
    "it only grows",
  )
  assert.deepEqual(
    out.filter((frame) => frame.drawn > 0),
    [],
    "the live page waits until the pop-up is still",
  )
  assert.ok((opened.at(-1)?.width ?? 0) > wide, "it fills the window")

  const closing = await watchFrames(page)
  await preview.getByRole("button", { name: "Close" }).click()
  await settled()
  const closed = await closing()
  const back = closed.filter((frame) => frame.stage === "back")
  assert.ok(back.length > 2, `the page shrinks over ${back.length} frames`)
  assert.deepEqual(
    back.filter((frame) => frame.drawn > 0),
    [],
    "the live page is gone before its picture moves",
  )
  assert.ok(
    back.every((frame, at) => frame.width <= (back[at - 1]?.width ?? Infinity) + 0.5),
    "it only shrinks",
  )
  near(back.at(-1), "it ends on the link it came from")
  assert.ok(
    back.every((frame) => !frame.linkSeen),
    "the link's words are drawn once while its copy flies",
  )
  assert.ok(
    back.every((frame) => frame.pressable),
    "the window takes presses while the copy flies over it",
  )
  assert.equal(
    await link.evaluate((element) => getComputedStyle(element).opacity),
    "1",
    "the link is back",
  )
  assert.ok(
    await link.evaluate((element) => element === document.activeElement),
    "the link has the keyboard again",
  )

  const halfway = await watchFrames(page)
  await link.click()
  await page.locator("[data-page-flight]").waitFor()
  await page.keyboard.press("Escape")
  await settled()
  const turned = await halfway()
  const last = turned.filter((frame) => frame.stage === "out").at(-1)
  const first = turned.find((frame) => frame.stage === "back")
  assert.ok(last && first, "closing while it grows sends it back")
  assert.ok(
    first.width < wide,
    `it turns from where it is (${last.width.toFixed(0)} to ${first.width.toFixed(0)} px), never from full size`,
  )
  assert.ok(
    turned.every((frame) => frame.drawn === 0),
    "no live page is ever drawn",
  )

  await link.click()
  await shownPage(page, NOTES, abort)
  const lost = await watchFrames(page)
  await link.evaluate((element) => (element.style.display = "none"))
  await page.keyboard.press("Escape")
  await settled()
  assert.deepEqual(
    (await lost()).filter((frame) => frame.stage === "back"),
    [],
    "with its link gone the pop-up closes at once",
  )
  await link.evaluate((element) => (element.style.display = ""))

  const moveLess = async (less: boolean) => {
    await page.emulateMedia({ reducedMotion: less ? "reduce" : "no-preference" })
    await waitFor(
      () => page.evaluate(() => document.documentElement.dataset.motion === "reduced"),
      (reduced) => reduced === less,
      abort,
      less ? "the window to move less" : "the window to move again",
    )
  }
  await moveLess(true)
  const calm = await watchFrames(page)
  await link.click()
  await shownPage(page, NOTES, abort)
  await page.keyboard.press("Escape")
  await settled()
  assert.deepEqual(
    (await calm()).filter((frame) => frame.stage === "out" || frame.stage === "back"),
    [],
    "with reduced motion nothing flies",
  )
  assert.equal((await livePages(page)).length, 0)

  await link.click()
  await shownPage(page, NOTES, abort)
  await moveLess(false)
  const stillOpened = await watchFrames(page)
  await page.keyboard.press("Escape")
  await settled()
  near(
    (await stillOpened()).filter((frame) => frame.stage === "back").at(-1),
    "a pop-up that opened without flying still ends on its link",
  )

  await link.click()
  await shownPage(page, NOTES, abort)
  await preview.getByRole("button", { name: "Open in panel" }).click()
  await preview.waitFor({ state: "detached" })
  await shownPage(page, NOTES, abort)
  const over = await watchFrames(page)
  await link.click()
  await page.locator("[data-page-flight]").waitFor()
  await page.locator("[data-page-flight]").waitFor({ state: "detached" })
  const flown = (await over()).filter((frame) => frame.stage === "out")
  const moving = flown.filter((frame) => frame.width < wide)
  assert.ok(
    moving.length > 2 && moving.some((frame) => frame.width < wide / 2),
    `it grows over a live page beneath, for ${moving.length} frames`,
  )
  assert.deepEqual(
    moving.filter((frame) => frame.held || frame.drawn > 0),
    [],
    "it moves only once the page beneath is pictured",
  )
}
