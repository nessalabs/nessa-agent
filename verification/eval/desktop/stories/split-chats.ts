import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"
import { runTurn } from "../artifacts.ts"

const PANE = ".project-chat [data-pane-key]"
const NAMES = ["Alpha plan", "Bravo plan", "Charlie plan"] as const
const ROOM = { width: 1500, height: 520 }
const long = Array.from({ length: 30 }, (_, line) => `Line ${line + 1}.`).join("\n\n")

const pane = (page: Page, name: string) => page.locator(`${PANE}[aria-label="${name}"]`)

const drawn = (page: Page) =>
  page.locator(PANE).evaluateAll((panes) =>
    panes
      .map((each) => ({
        name: each.getAttribute("aria-label"),
        left: each.getBoundingClientRect().left,
      }))
      .sort((one, other) => one.left - other.left)
      .map((each) => each.name),
  )

const boxOf = async (each: Locator) => {
  const box = await each.boundingBox()
  assert.ok(box, "it is drawn")
  return box
}

export default story(
  {
    rule: "SPLITCHAT-006",
    scenario: "split-chats-name-close-and-park-one-by-one",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page, errors } = await people.owner.window("chromium", { host: "desktop" })
    const agent = world.agent("codex")
    for (const name of NAMES) {
      const { sessionId } = await newChat(owner, {
        sessionId: randomUUID(),
        requestId: randomUUID(),
        agent: agent.kind,
      })
      await runTurn(owner, agent, sessionId, name, [], long, abort)
    }
    await page.setViewportSize(ROOM)
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    const shows = (names: readonly string[], what: string) =>
      waitFor(
        () => drawn(page),
        (now) => JSON.stringify(now) === JSON.stringify(names),
        abort,
        what,
      )
    const rows = page.locator(".issues-side-nav [data-space]")
    const openAll = async () => {
      const [first, ...others] = NAMES
      await page.locator(".issues-side .issues-side-new").click()
      await page.getByRole("combobox", { name: "Ask anything" }).fill(first)
      await page
        .getByRole("option", { name: first })
        .filter({ hasNotText: /Ask in a chat|search$/ })
        .first()
        .click()
      await shows([first], "the first chat to open alone")
      for (const [at, name] of others.entries()) {
        const last = pane(page, NAMES[at] ?? first)
        await last.hover()
        await last.getByRole("button", { name: "Pane actions" }).click()
        await page.getByRole("menuitem", { name: "Open beside" }).click()
        await page.getByRole("combobox").last().fill(name)
        await page.getByRole("option", { name }).first().click()
        await shows(NAMES.slice(0, at + 2), `${name} to open beside`)
      }
    }

    await openAll()
    assert.equal(await rows.count(), 1, "the three chats are one entry in Recents")
    for (const name of NAMES) {
      await pane(page, name).hover()
      await page.mouse.wheel(0, 3000)
      const title = pane(page, name).locator(".workspace-pane-name[data-shown]")
      await title.waitFor()
      assert.equal(await title.locator(".workspace-pane-title").textContent(), name)
      assert.equal(await title.locator("svg, img").first().isVisible(), true)
    }

    const ends = await Promise.all(
      NAMES.map(async (name) => {
        const [box, close] = await Promise.all([
          boxOf(pane(page, name)),
          boxOf(pane(page, name).getByRole("button", { name: "Close pane" })),
        ])
        return Math.round(box.x + box.width - close.x - close.width)
      }),
    )
    assert.ok(
      ends.slice(0, -1).every((gap) => gap <= 8),
      `a chat's buttons end at its own edge: ${ends.join(", ")}`,
    )
    const add = await boxOf(page.locator(".workspace-titlebar-extra .issues-add"))
    const lastClose = await boxOf(
      pane(page, NAMES[2]).getByRole("button", { name: "Close pane" }),
    )
    assert.ok(lastClose.x + lastClose.width <= add.x, "Add covers no button")

    const grab = async (name: string) => {
      const bar = await boxOf(pane(page, name).locator("[data-drag-pane]"))
      await page.mouse.move(bar.x + 30, bar.y + bar.height / 2)
      await page.mouse.down()
      await page.mouse.move(bar.x + 60, bar.y + bar.height / 2, { steps: 4 })
      await page.locator(".split-panes-ghost:not([data-drag-waiting])").waitFor()
    }
    await grab("Bravo plan")
    const clipped = await page
      .locator(".split-panes-layer")
      .evaluate((layer) => layer.getBoundingClientRect().top)
    assert.equal(clipped, 0, "the carried card is drawn over the window's top row too")
    await page.locator(".project-park-hint").waitFor()
    await page.keyboard.press("Escape")
    await page.mouse.up()
    await page.locator(".project-park-hint").waitFor({ state: "detached" })
    await shows(NAMES, "Escape to leave every chat where it was")

    await pane(page, "Bravo plan").locator("[data-composer-field]").click()
    await page.keyboard.press("ControlOrMeta+w")
    await shows(["Alpha plan", "Charlie plan"], "the close key to close the middle chat")
    await pane(page, "Alpha plan").hover()
    await pane(page, "Alpha plan").getByRole("button", { name: "Close pane" }).click()
    await shows(["Charlie plan"], "the first chat to close by itself")
    assert.equal(await rows.count(), 1, "the entry stays with the chat that is left")
    await page.keyboard.press("ControlOrMeta+w")
    await waitFor(
      () => rows.count(),
      (count) => count === 0,
      abort,
      "the entry to close with its last chat",
    )

    await openAll()
    await grab("Bravo plan")
    const spot = await boxOf(page.locator(".project-park-hint"))
    await page.mouse.move(spot.x + spot.width / 2, spot.y + spot.height / 2, { steps: 8 })
    await page.locator(".project-park[data-over]").waitFor()
    await page.mouse.up()
    await shows(
      ["Alpha plan", "Charlie plan"],
      "only the dragged chat to leave the split",
    )
    const pill = page.locator(".project-park-pill")
    assert.equal(await pill.getAttribute("aria-label"), "1 parked")
    await pill.click()
    await page.getByRole("button", { name: "Move Bravo plan to tabs" }).click()
    await shows(["Bravo plan"], "the parked chat to come back as a tab")
    assert.deepEqual(errors(), [])
  },
)
