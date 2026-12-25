import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, mock, story } from "../../src/index.ts"
import { motionSettled } from "../pages/motion.ts"
import { makeChannel } from "../stores.ts"

const SURFACE = '[data-flip="region"][data-flip-id="issues-page"]'

interface Frame {
  readonly sidebarRight: number
  readonly surfaceLeft: number
  readonly surfaceRight: number
  readonly art: boolean
}

async function toggle(page: Page): Promise<readonly Frame[]> {
  return page.evaluate(async (surfaceSelector) => {
    const find = (selector: string) => {
      const found = document.querySelector<HTMLElement>(selector)
      if (!found) throw new Error(`${selector} is not on the page`)
      return found
    }
    const read = () => {
      const surface = find(surfaceSelector).getBoundingClientRect()
      return {
        sidebarRight: find("#workspace-sidebar").getBoundingClientRect().right,
        surfaceLeft: surface.left,
        surfaceRight: surface.right,
        art: Array.from(
          document.querySelectorAll<HTMLElement>(".desktop-header[data-sliver]"),
        ).some((each) => each.offsetWidth > 0),
      }
    }
    const frames = [read()]
    find('[aria-controls="workspace-sidebar"]').click()
    const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve))
    do {
      frames.push(read())
      await nextFrame()
    } while (document.documentElement.hasAttribute("data-split-flipping"))
    frames.push(read())
    return frames
  }, SURFACE)
}

function movesAsOne(frames: readonly Frame[], where: string) {
  const before = frames[0]
  const after = frames[frames.length - 1]
  assert.ok(
    Math.abs(before.surfaceLeft - after.surfaceLeft) > 100,
    `${where}: the page takes the sidebar's room (${before.surfaceLeft} to ${after.surfaceLeft})`,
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
  frames.forEach((frame, at) => {
    const gap = frame.surfaceLeft - frame.sidebarRight
    assert.ok(
      gap >= -1 && gap <= 20,
      `${where}: frame ${at} keeps the page beside the sidebar (gap ${gap})`,
    )
    assert.ok(
      Math.abs(frame.surfaceRight - before.surfaceRight) <= 1,
      `${where}: frame ${at} keeps the page's right edge (${frame.surfaceRight}, was ${before.surfaceRight})`,
    )
    assert.equal(frame.art, false, `${where}: frame ${at} shows no header art`)
  })
}

export default story(
  {
    rule: "COLUMNS-002",
    scenario: "sidebar-and-page-slide-as-one",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const named = randomUUID()
    await makeChannel(owner, named)

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    const project = page
      .locator(".issues-side")
      .getByText(`Channel ${named.slice(0, 8)}`, { exact: true })
      .first()
    await project.waitFor()

    const everyWay = async (where: string) => {
      await page.locator(SURFACE).waitFor()
      for (const way of ["hides", "shows"]) {
        await motionSettled(page, abort, `${where}: the window to settle`)
        movesAsOne(await toggle(page), `${where}, sidebar ${way}`)
      }
    }
    await everyWay("Tasks")
    await project.click()
    await page.locator(".project-page").waitFor()
    await everyWay("a project")
  },
)
