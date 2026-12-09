import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { chat } from "../pages/chat.ts"
import { STEP_MS } from "../turns.ts"

const SWITCHER_KEY = process.platform === "darwin" ? "Meta+k" : "Control+k"
const SUBAGENTS_SESSION = "Retry budget for ACP reconnects"

async function scrollGap(page: Page) {
  return page.evaluate(() => {
    const node = document.querySelector("[data-subagent-scroll]")
    if (!node) return null
    return {
      top: node.scrollTop,
      height: node.scrollHeight,
      client: node.clientHeight,
      gap: node.scrollHeight - node.scrollTop - node.clientHeight,
    }
  })
}

async function openSampleSubagentsSession(page: Page, origin: string) {
  await page.goto(`${origin}/desktop.html`, {
    waitUntil: "domcontentloaded",
    timeout: STEP_MS,
  })
  await page.locator(".workspace-pane").first().waitFor({
    state: "visible",
    timeout: STEP_MS,
  })
  await page.keyboard.press(SWITCHER_KEY)
  const switcherField = page.locator(".switcher-field")
  await switcherField.waitFor({ state: "visible", timeout: STEP_MS })
  await page.keyboard.type(SUBAGENTS_SESSION)
  await page.keyboard.press("Enter")
  await page
    .locator(".workspace-widget-card")
    .first()
    .waitFor({ state: "visible", timeout: STEP_MS })
}

export default story(
  {
    rule: "THREAD-011",
    scenario: "subagents-listed-and-opened",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium")
    const page = window.page
    const origin = new URL(page.url()).origin
    await page.setViewportSize({ width: 1440, height: 900 })
    await openSampleSubagentsSession(page, origin)

    const panesBefore = await page.locator(".workspace-pane").count()
    await page
      .locator(".workspace-widget-card")
      .getByRole("button", { name: "Open" })
      .click({ timeout: STEP_MS })
    await page
      .locator(".workspace-panel-widget [data-subagent-list]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(await page.locator(".workspace-pane").count(), panesBefore)

    const namesInOrder = await page
      .locator("[data-subagent-row]")
      .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-subagent-name")))
    assert.deepEqual(namesInOrder, ["Mara", "Idris", "Nia", "Sol"])

    const sections = await page.locator("[data-subagent-group]").evaluateAll((groups) =>
      groups.map(
        (group) =>
          `${group.getAttribute("data-subagent-group")}:${Array.from(
            group.querySelectorAll("[data-subagent-row]"),
          )
            .map((row) => row.getAttribute("data-subagent-name"))
            .join(",")}`,
      ),
    )
    assert.deepEqual(sections, ["ongoing:Mara,Idris,Nia", "ended:Sol"])
    assert.equal(
      await page.locator('[data-subagent-panel] [data-slot="avatar-stack"]').count(),
      0,
    )
    assert.ok(
      (
        await page.locator('[data-subagent-row][data-subagent-name="Sol"]').innerText()
      ).includes("Closed"),
    )
    assert.equal(await page.locator("[data-subagent-panel] textarea").count(), 0)

    await page
      .locator('[data-subagent-row][data-subagent-name="Mara"]')
      .click({ timeout: STEP_MS })
    await page
      .locator("[data-subagent-detail]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    const focused = await page.evaluate(() => {
      const detail = document.querySelector("[data-subagent-detail]")
      return Boolean(detail && detail.contains(document.activeElement))
    })
    assert.equal(focused, true, "focus left the open subagent detail")

    const crumbs = await page
      .locator('.workspace-panel-widget [data-slot="breadcrumb"]')
      .evaluateAll((trails) => trails.map((trail) => trail.textContent?.trim() ?? ""))
    assert.equal(crumbs.length, 1)
    assert.ok(crumbs[0].endsWith("Mara"))

    const beforeScroll = await scrollGap(page)
    assert.ok(beforeScroll !== null && beforeScroll.height > beforeScroll.client + 40)

    const initialMessages = await page
      .locator("[data-subagent-messages] .workspace-message")
      .count()
    await waitFor(
      async () =>
        (await page.locator("[data-subagent-messages] .workspace-message").count()) >
        initialMessages,
      (grew) => grew,
      abort,
      "Mara's transcript to receive a new line while pinned at the bottom",
    )
    const pinnedGap = await scrollGap(page)
    assert.ok(pinnedGap !== null && pinnedGap.gap < 40)

    await page.locator("[data-subagent-scroll]").evaluate((node) => {
      node.scrollTop = 0
      node.dispatchEvent(new Event("scroll", { bubbles: true }))
    })
    const parkedMessages = await page
      .locator("[data-subagent-messages] .workspace-message")
      .count()
    await waitFor(
      async () =>
        (await page.locator("[data-subagent-messages] .workspace-message").count()) >
        parkedMessages,
      (grew) => grew,
      abort,
      "Mara's transcript to receive another line after scrolling up",
    )
    const stayedGap = await scrollGap(page)
    assert.ok(stayedGap !== null && stayedGap.top <= 8)

    await page.keyboard.press("Escape")
    await page
      .locator("[data-subagent-list]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await page.keyboard.press("Escape")
    assert.equal(await page.locator(".workspace-pane").count(), panesBefore)
    assert.ok((await page.locator(".workspace-panel-widget").count()) > 0)

    await page
      .locator(".workspace-panel-widget-head")
      .getByRole("button", { name: "Open in Window" })
      .click({ timeout: STEP_MS })
    await page
      .locator(".workspace-widget-window")
      .waitFor({ state: "visible", timeout: STEP_MS })
    const windowMetrics = await page.evaluate(() => {
      const widget = document.querySelector(".workspace-widget-window")
      const toolbar = document.querySelector(".workspace-titlebar")
      const panes = document.querySelector(".split-panes-grid")
      if (!widget || !toolbar || !panes) return null
      const sample = document.createElement("span")
      sample.style.cssText =
        "position:absolute;visibility:hidden;background:var(--background)"
      widget.append(sample)
      const background = getComputedStyle(sample).backgroundColor
      sample.remove()
      return {
        top: widget.getBoundingClientRect().top,
        toolbarBottom: toolbar.getBoundingClientRect().bottom,
        fill: getComputedStyle(widget).backgroundColor,
        background,
        panesVisibility: getComputedStyle(panes).visibility,
      }
    })
    assert.ok(windowMetrics !== null)
    assert.ok(Math.abs(windowMetrics.top - windowMetrics.toolbarBottom) <= 1)
    assert.equal(windowMetrics.fill, windowMetrics.background)
    assert.equal(windowMetrics.panesVisibility, "hidden")

    await page
      .locator('.workspace-widget-window [data-subagent-row][data-subagent-name="Mara"]')
      .click({ timeout: STEP_MS })
    await page
      .locator(".workspace-widget-window [data-subagent-detail]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await page.keyboard.press("Escape")
    await page
      .locator(".workspace-widget-window [data-subagent-list]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await page.keyboard.press("Escape")
    await page
      .locator(".workspace-widget-window")
      .waitFor({ state: "detached", timeout: STEP_MS })

    await page
      .locator(".workspace-panel-widget-head")
      .getByRole("button", { name: "Open in Window" })
      .click({ timeout: STEP_MS })
    await page
      .locator(".workspace-widget-window")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await page
      .locator(".workspace-widget-window")
      .getByRole("button", { name: "Back to Panel" })
      .click({ timeout: STEP_MS })
    await page
      .locator(".workspace-widget-window")
      .waitFor({ state: "detached", timeout: STEP_MS })
    assert.ok((await page.locator(".workspace-panel-widget").count()) > 0)

    await page.setViewportSize({ width: 1000, height: 560 })
    await openSampleSubagentsSession(page, origin)
    await page
      .locator(`${chat.focusedPane} [data-chat-context-button]`)
      .click({ timeout: STEP_MS })
    await page
      .locator("[data-chat-context] [data-subagent-stack]")
      .waitFor({ state: "visible", timeout: STEP_MS })

    const stackInfo = await page.evaluate(() => {
      const stack = document.querySelector("[data-chat-context] [data-subagent-stack]")
      return {
        faces: stack
          ? Array.from(stack.querySelectorAll('[data-slot="avatar-face"]')).map((node) =>
              node.getAttribute("aria-label"),
            )
          : [],
        more: stack?.querySelector('[data-slot="avatar-more"]')?.textContent ?? "",
      }
    })
    assert.deepEqual(stackInfo.faces, ["Mara, working", "Idris", "Nia"])
    assert.equal(stackInfo.more, "+1")

    const narrowPanesBefore = await page.locator(".workspace-pane").count()
    await page.locator("[data-subagent-stack]").click({ timeout: STEP_MS })
    await page
      .locator(".workspace-panel-widget [data-subagent-list]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(await page.locator(".workspace-pane").count(), narrowPanesBefore)
    assert.deepEqual(window.errors(), [])
  },
)
