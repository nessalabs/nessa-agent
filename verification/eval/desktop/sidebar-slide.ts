import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import { type CheckContext, waitFor } from "../src/index.ts"
import { motionSettled } from "./pages/motion.ts"
import { makeChannel } from "./stores.ts"
import { commandKey } from "../src/command-key.ts"

const SURFACES = {
  issues: ".issues-content > .issues-inset, .project-tab-body",
  columns: ".workspace-list",
  sidebar: ".workspace-chat",
}

interface Frame {
  readonly at: number
  readonly sliding: boolean
  readonly window: string
  readonly sidebarRight: number
  readonly surfaceLeft: number
  readonly surfaceRight: number
  readonly art: boolean
  readonly firstControlLeft: number
  readonly lastControlRight: number
  readonly places: readonly number[]
  readonly drawn: readonly number[]
}

async function toggle(
  page: Page,
  surface: string,
  again: readonly number[] = [],
): Promise<readonly Frame[]> {
  return page.evaluate(
    async ({ surfaceSelector, again }) => {
      const find = (selector: string) => {
        const found = document.querySelector<HTMLElement>(selector)
        if (!found) throw new Error(`${selector} is not on the page`)
        return found
      }
      const read = () => {
        const page = find(surfaceSelector)
        const surface = page.getBoundingClientRect()
        const controls = Array.from(page.querySelectorAll("button"), (button) =>
          button.getBoundingClientRect(),
        ).filter(({ width }) => width > 0)
        const beside = Array.from(
          document.querySelectorAll<HTMLElement>(
            ".issues-content *, .workspace-list *, .workspace-chat *",
          ),
        ).filter((each) => !each.parentElement?.closest("svg"))
        return {
          at: Number(document.timeline.currentTime),
          sliding: document.documentElement.hasAttribute("data-split-flipping"),
          window: [
            ...Array.from(find("[data-workspace]").attributes)
              .filter(({ name }) =>
                /^data-(sidebar|panes-alone|spare|fold|peek)/.test(name),
              )
              .map(({ name, value }) => `${name.slice(5)}=${value}`),
            ...[page, find("#workspace-sidebar")].flatMap((each) =>
              each
                .getAnimations()
                .map(({ playState, playbackRate, currentTime }) =>
                  [playState, `x${playbackRate}`, Math.round(Number(currentTime))].join(
                    " ",
                  ),
                ),
            ),
          ].join("; "),
          sidebarRight: find("#workspace-sidebar").getBoundingClientRect().right,
          surfaceLeft: surface.left,
          surfaceRight: surface.right,
          art: Array.from(
            document.querySelectorAll<HTMLElement>(".desktop-header[data-sliver]"),
          ).some((each) => each.offsetWidth > 0),
          firstControlLeft: Math.min(...controls.map(({ left }) => left)),
          lastControlRight: Math.max(...controls.map(({ right }) => right)),
          places: beside.map((each) => each.getBoundingClientRect().left),
          drawn: beside
            .filter(
              (each) =>
                each.matches("svg, img, video, canvas, input, textarea, button") ||
                (each.childElementCount === 0 && each.textContent !== ""),
            )
            .map((each) => each.getBoundingClientRect().left),
        }
      }
      const frames = [read()]
      const press = () => find('[aria-controls="workspace-sidebar"]').click()
      const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve))
      press()
      for (const frameCount of again) {
        for (let frame = 0; frame < frameCount; frame++) {
          frames.push(read())
          await nextFrame()
        }
        press()
      }
      const flipping = () => document.documentElement.hasAttribute("data-split-flipping")
      const drawnAs = (frame: ReturnType<typeof read> | undefined) =>
        JSON.stringify({ ...frame, at: 0, window: "" })
      let begun = flipping()
      let waited = 0
      do {
        const frame = read()
        const still = !begun && waited > 0 && drawnAs(frame) === drawnAs(frames.at(-1))
        if (!still) frames.push(frame)
        await nextFrame()
        begun ||= flipping()
        waited += 1
      } while (flipping() || (!begun && waited < 20))
      frames.push(read())
      return frames
    },
    { surfaceSelector: surface, again },
  )
}

function staysBesideTheSidebar(frames: readonly Frame[], where: string, fills = true) {
  const right = frames[0].surfaceRight
  const restingGap = frames[0].surfaceLeft - frames[0].sidebarRight
  frames.forEach((frame, at) => {
    const gap = frame.surfaceLeft - frame.sidebarRight
    assert.ok(
      Math.abs(gap - restingGap) <= 1,
      `${where}: frame ${at} keeps the page beside the sidebar (gap ${gap}, at rest ${restingGap})`,
    )
    assert.ok(
      !fills || Math.abs(frame.surfaceRight - right) <= 1,
      `${where}: frame ${at} keeps the page's right edge (${frame.surfaceRight}, was ${right})`,
    )
    assert.equal(frame.art, false, `${where}: frame ${at} shows no header art`)
  })
}

function controlsKeepTheirEdges(frames: readonly Frame[], where: string) {
  for (const read of [
    (frame: Frame) => frame.firstControlLeft - frame.surfaceLeft,
    (frame: Frame) => frame.surfaceRight - frame.lastControlRight,
  ]) {
    const ends = [read(frames[0]), read(frames[frames.length - 1])]
    frames.forEach((frame, at) => {
      const inset = read(frame)
      assert.ok(
        inset >= Math.min(...ends) - 1 && inset <= Math.max(...ends) + 1,
        `${where}: frame ${at} keeps the outer controls beside the page's edges (${inset}, at rest ${ends})`,
      )
    })
  }
}

function whatItSaw(frames: readonly Frame[]): string {
  return frames
    .slice(0, 6)
    .map(
      ({ at, sliding, surfaceLeft, sidebarRight, window }) =>
        `${Math.round(at - frames[0].at)} ms ${sliding ? "sliding" : "still"} at ${surfaceLeft}, sidebar to ${sidebarRight} (${window})`,
    )
    .join(", ")
}

function leavesFromRest(frames: readonly Frame[], where: string) {
  const [rest, first, second] = frames
  for (const [before, after] of [
    [rest.places, first.places],
    [rest.drawn, second.drawn],
  ]) {
    assert.equal(after.length, before.length, `${where}: the same page is drawn`)
    assert.deepEqual(
      before.filter((left, at) => Math.abs(after[at] - left) > 1),
      [],
      `${where}: everything beside the sidebar leaves from its place (${whatItSaw(frames)})`,
    )
  }
}

function movesAsOne(frames: readonly Frame[], where: string, fills = true) {
  const before = frames[0]
  const after = frames[frames.length - 1]
  assert.ok(
    Math.abs(before.surfaceLeft - after.surfaceLeft) > 100,
    `${where}: the page takes the sidebar's room (${before.surfaceLeft} to ${after.surfaceLeft}: ${whatItSaw(frames)})`,
  )
  assert.ok(
    Math.abs(frames[1].surfaceLeft - before.surfaceLeft) <= 1,
    `${where}: the page leaves from where it was (${before.surfaceLeft}, then ${frames[1].surfaceLeft})`,
  )
  const low = Math.min(before.surfaceLeft, after.surfaceLeft)
  const high = Math.max(before.surfaceLeft, after.surfaceLeft)
  assert.ok(
    frames.some(({ surfaceLeft }) => surfaceLeft > low + 2 && surfaceLeft < high - 2),
    `${where}: the page is drawn on its way`,
  )
  staysBesideTheSidebar(frames, where, fills)
}

async function sidebarBackMidSplit(page: Page, surface: string) {
  const watched = page.evaluate(async (surfaceSelector) => {
    const find = (selector: string) => {
      const found = document.querySelector<HTMLElement>(selector)
      if (!found) throw new Error(`${selector} is not on the page`)
      return found
    }
    const read = () => {
      const sidebarRight = find("#workspace-sidebar").getBoundingClientRect().right
      return {
        sidebarRight,
        gap: find(surfaceSelector).getBoundingClientRect().left - sidebarRight,
      }
    }
    const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve))
    const rest = read()
    document.documentElement.setAttribute("data-watching-split", "")
    while (Math.abs(read().sidebarRight - rest.sidebarRight) < 4) await nextFrame()
    find('[aria-controls="workspace-sidebar"]').click()
    const frames: ReturnType<typeof read>[] = []
    const away = () => Math.abs(read().sidebarRight - rest.sidebarRight) > 1
    do {
      await nextFrame()
      frames.push(read())
    } while (
      document.documentElement.hasAttribute("data-split-flipping") ||
      (away() && frames.length < 600)
    )
    document.documentElement.removeAttribute("data-watching-split")
    return { rest, frames }
  }, surface)
  await page.locator("html[data-watching-split]").waitFor({ state: "attached" })
  await page.keyboard.press(`${await commandKey(page)}+d`)
  const { rest, frames } = await watched
  const end = frames[frames.length - 1]
  assert.ok(
    Math.abs(end.sidebarRight - rest.sidebarRight) <= 1,
    `the sidebar is back (${end.sidebarRight}, was ${rest.sidebarRight})`,
  )
  frames.forEach(({ gap }, at) =>
    assert.ok(
      Math.abs(gap - rest.gap) <= 2,
      `mid-split: frame ${at} keeps the page beside the sidebar (gap ${gap}, at rest ${rest.gap})`,
    ),
  )
}

const FILLED_IN_MS = 400
const LONGEST_FILLING_IN_MS = 15_000

async function atRest(page: Page, abort: AbortSignal, what: string): Promise<void> {
  await waitFor(
    () =>
      page.evaluate(() => {
        const drawsPane = Array.from(
          document.querySelectorAll<HTMLElement>('[data-flip="pane"]'),
        ).some((pane) => pane.offsetWidth > 0)
        return drawsPane && document.querySelector("[data-list-held]") !== null
      }),
    (changing) => !changing,
    abort,
    `${what}, its panes drawn`,
  )
  await page.evaluate(
    ({ quietMs, longestMs }) =>
      new Promise<void>((filledIn, neverStill) => {
        const done = () => {
          observer.disconnect()
          clearTimeout(limit)
          filledIn()
        }
        const limit = setTimeout(() => {
          observer.disconnect()
          clearTimeout(timer)
          neverStill(new Error(`the page still changes after ${longestMs}ms`))
        }, longestMs)
        let timer = setTimeout(done, quietMs)
        const observer = new MutationObserver(() => {
          clearTimeout(timer)
          timer = setTimeout(done, quietMs)
        })
        observer.observe(document.body, {
          childList: true,
          characterData: true,
          subtree: true,
        })
      }),
    { quietMs: FILLED_IN_MS, longestMs: LONGEST_FILLING_IN_MS },
  )
  await motionSettled(page, abort, what)
}

interface OpeningWindow extends Window {
  sidebarWhileOpening?: { right: number; moving: boolean }[]
}

async function opensFolded(page: Page, abort: AbortSignal) {
  await page.addInitScript(() => {
    const frames: { right: number; moving: boolean }[] = []
    ;(window as OpeningWindow).sidebarWhileOpening = frames
    const look = () => {
      const sidebar = document.querySelector("#workspace-sidebar")
      if (sidebar)
        frames.push({
          right: sidebar.getBoundingClientRect().right,
          moving: document.documentElement.hasAttribute("data-split-flipping"),
        })
      if (frames.length < 90) requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.reload()
  const frames = await waitFor(
    () => page.evaluate(() => (window as OpeningWindow).sidebarWhileOpening ?? []),
    ({ length }) => length >= 90,
    abort,
    "a narrow window to open",
  )
  assert.deepEqual(
    frames.filter(({ right, moving }) => right > 0 || moving),
    [],
    "a narrow window opens with its sidebar folded and still",
  )
}

export async function slidesAsOne(page: Page, project: Locator, abort: AbortSignal) {
  await page.setViewportSize({ width: 1440, height: 900 })
  const show = async (layout: keyof typeof SURFACES) => {
    await page.evaluate(
      (chosen) => window.localStorage.setItem("nessa.desktop.workspace-layout", chosen),
      layout,
    )
    await page.reload()
    await page.locator(SURFACES[layout]).first().waitFor()
    if (layout !== "issues")
      await page.locator(".workspace-chat [contenteditable]").first().waitFor()
  }
  const everyWay = async (where: string, layout: keyof typeof SURFACES) => {
    const surface = SURFACES[layout]
    const fills = layout !== "columns"
    for (const way of ["hides", "shows"]) {
      await atRest(page, abort, `${where}: the window to settle`)
      const frames = await toggle(page, surface)
      leavesFromRest(frames, `${where}, sidebar ${way}`)
      movesAsOne(frames, `${where}, sidebar ${way}`, fills)
      controlsKeepTheirEdges(frames, `${where}, sidebar ${way}`)
    }
    await atRest(page, abort, `${where}: the window to settle`)
    staysBesideTheSidebar(
      await toggle(page, surface, [8, 6, 9]),
      `${where}, toggled on its way`,
      fills,
    )
  }

  await show("issues")
  await project.waitFor()
  await everyWay("Tasks", "issues")
  await project.click()
  await page.locator(".project-page").waitFor()
  await everyWay("a project", "issues")
  await show("columns")
  await everyWay("the columns layout", "columns")
  await atRest(page, abort, "the columns layout: the window to settle")
  const sidebarWidth = () =>
    page.locator("#workspace-sidebar").evaluate((sidebar) => sidebar.clientWidth)
  const wide = await sidebarWidth()
  await page.setViewportSize({ width: 1000, height: 900 })
  await waitFor(
    sidebarWidth,
    (width) => width < wide,
    abort,
    "a narrower window: the sidebar to narrow with it",
  )
  await atRest(page, abort, "a narrower window: the window to settle")
  await sidebarBackMidSplit(page, ".workspace-list-inner")
  await atRest(page, abort, "the split: the window to settle")
  await page.setViewportSize({ width: 1440, height: 900 })
  await show("sidebar")
  await everyWay("the sidebar layout", "sidebar")
  await opensFolded(page, abort)
}

export async function sidebarAndPageSlideAsOne(
  browser: "chromium" | "webkit",
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const owner = await people.owner.app()
  const named = randomUUID()
  await makeChannel(owner, named)
  const { page } = await people.owner.window(browser, { host: "desktop" })
  const project = page
    .locator(".issues-side")
    .getByText(`Channel ${named.slice(0, 8)}`, { exact: true })
    .first()
  await slidesAsOne(page, project, abort)
}
