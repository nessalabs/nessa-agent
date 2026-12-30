import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SESSIONS = 79
const PARALLEL = 8
const DEADLINE_MS = 10_000
const OVERVIEW_LISTED = "[data-overview-listed]"
const OVERVIEW_ITEM = "[data-overview-item]"
const OVERVIEW_SCROLL = ".agents-overview-scroll"

export default story(
  {
    rule: "AMBIENT-001",
    scenario: "ambient-light-texture-and-79-row-overview-show-all",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    await waitFor(
      () => page.locator(".desktop-ambient-light-low").count(),
      (count) => count > 0,
      abort,
      "ambient light layer to render",
    )

    const light = await page.evaluate(() => {
      const el = document.querySelector(".desktop-ambient-light")
      const ambient = document.querySelector(".desktop-ambient")
      if (!el || !ambient) return null
      const style = getComputedStyle(el)
      const root = getComputedStyle(ambient)
      return {
        filter: style.filter,
        width: style.width,
        scale: root.getPropertyValue("--ambient-scale").trim(),
        count: document.querySelectorAll(".desktop-ambient-light").length,
      }
    })
    assert.ok(light, "ambient light elements exist")
    assert.equal(light.count, 2, "window renders two ambient lights")
    assert.equal(
      light.filter,
      "none",
      "ambient light uses scaled texture without CSS blur",
    )
    assert.equal(light.width, "192px", "ambient light texture width is 192px")
    assert.ok(Number(light.scale) > 1, `ambient scale > 1, got ${light.scale}`)

    const ids = Array.from({ length: SESSIONS }, () => randomUUID())
    for (let start = 0; start < ids.length; start += PARALLEL) {
      const batch = ids.slice(start, start + PARALLEL)
      await Promise.all(
        batch.map(async (conversationId, offset) => {
          await newChat(client, { sessionId: conversationId, agent: agent.kind })
          await sendText(client, conversationId, `overview row ${start + offset}`)
          await waitFor(
            async () => {
              const view = await client.sessions.get({ sessionId: conversationId })
              return view.messages.some((message) => message.status === "completed")
            },
            (done) => done,
            abort,
            `seeded overview chat ${start + offset} to settle`,
          )
        }),
      )
    }

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await waitFor(
      () => page.locator(OVERVIEW_LISTED).count(),
      (count) => count > 0,
      AbortSignal.any([abort, AbortSignal.timeout(DEADLINE_MS)]),
      "Agents overview initial list to finish within 10s",
    )

    const showAll = page.getByRole("button", { name: "Show all", exact: true })
    await waitFor(
      () => showAll.count(),
      (count) => count > 0,
      AbortSignal.any([abort, AbortSignal.timeout(DEADLINE_MS)]),
      "Show all button to be offered within 10s",
    )
    await showAll.click()
    await waitFor(
      () => page.locator(OVERVIEW_LISTED).count(),
      (count) => count > 0,
      AbortSignal.any([abort, AbortSignal.timeout(DEADLINE_MS)]),
      "Agents overview Show all to finish within 10s",
    )
    const scroller = page.locator(OVERVIEW_SCROLL)
    await scroller.evaluate((list) => list.scrollTo({ top: 0 }))
    const seen = new Set<string>()
    await waitFor(
      async () => {
        const drawn = await page
          .locator(OVERVIEW_ITEM)
          .evaluateAll((rows) =>
            rows.map((row) => (row as HTMLElement).dataset.overviewItem ?? ""),
          )
        for (const id of drawn) seen.add(id)
        await scroller.evaluate((list) =>
          list.scrollBy({ top: list.clientHeight / 2, behavior: "instant" }),
        )
        return seen.size
      },
      (count) => count >= SESSIONS,
      AbortSignal.any([abort, AbortSignal.timeout(DEADLINE_MS)]),
      `scrolling the Agents overview to pass all ${SESSIONS} chats`,
    )
    assert.deepEqual([...seen].sort(), [...ids].sort(), "each chat has one row")
    assert.ok(
      (await page.locator(OVERVIEW_ITEM).count()) < SESSIONS,
      "only the rows near the screen are drawn",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
