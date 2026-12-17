import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const WORKSPACE = "[data-workspace]"
const LIST_SEARCH_INPUT = ".workspace-list .workspace-search input"
const SESSION_LIST_ROW = ".workspace-list [data-session-row]"
const OVERVIEW = ".workspace-overview-layer"
const OVERVIEW_ITEM = "[data-overview-item]"
const PANE = "[data-pane-key]"

const SEEDED_COUNT = 12

export default story(
  {
    rule: "WSLOAD-001",
    scenario: "workspace-seeded-list-search-overview-and-split-journeys",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })

    const ids: string[] = []
    for (let i = 0; i < SEEDED_COUNT; i += 1) {
      ids.push(randomUUID())
    }
    await Promise.all(
      ids.map(async (conversationId, index) => {
        await client.conversation.create({ conversationId, agent: agent.kind })
        await client.conversation.submit(
          client.conversation.prepare(
            conversationId,
            `workspace load seeded session ${index + 1}`,
          ),
        )
      }),
    )
    await waitFor(
      async () => {
        const listed = await client.conversation.list({})
        return ids.every((id) =>
          listed.conversations.some((each) => each.conversationId === id),
        )
      },
      (ready) => ready,
      abort,
      "all seeded conversations to appear in gateway list",
    )

    await waitFor(
      () => page.locator(SESSION_LIST_ROW).count(),
      (count) => count >= SEEDED_COUNT,
      abort,
      "seeded conversations to render in session list",
    )

    const search = page.locator(LIST_SEARCH_INPUT).first()
    await waitFor(
      () => search.isVisible(),
      (visible) => visible,
      abort,
      "session list search input to be visible",
    )
    await search.fill("zzzz-not-a-session")
    await waitFor(
      () => page.locator(SESSION_LIST_ROW).count(),
      (count) => count === 0,
      abort,
      "unmatched search to filter out all rows",
    )
    await search.fill("")
    await waitFor(
      () => page.locator(SESSION_LIST_ROW).count(),
      (count) => count >= SEEDED_COUNT,
      abort,
      "clearing search to restore all seeded rows",
    )

    const targetRow = chatRow(page, ids[0]).first()
    await targetRow.click()
    await waitFor(
      () => page.getByText("workspace load seeded session 1").count(),
      (count) => count > 0,
      abort,
      "clicked seeded session to open in pane",
    )

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    await waitFor(
      () =>
        page.evaluate(
          ([overviewSel, workspaceSel]) =>
            Boolean(document.querySelector(`${overviewSel}[data-open]`)) &&
            document.querySelector(workspaceSel)?.getAttribute("data-content") ===
              "agents",
          [OVERVIEW, WORKSPACE],
        ),
      (open) => open,
      abort,
      "Agents overview to open on seeded workspace",
    )
    await page.getByRole("button", { name: "Show All", exact: true }).click()
    await waitFor(
      () => page.locator(OVERVIEW_ITEM).count(),
      (count) => count > 0,
      abort,
      "Agents overview to render seeded rows",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () =>
        page.evaluate(
          (sel) => document.querySelector(sel)?.getAttribute("data-content") === "panes",
          WORKSPACE,
        ),
      (back) => back,
      abort,
      "Escape to return from Agents overview to panes",
    )

    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "split beside on seeded workspace",
    )
    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "close split pane on seeded workspace",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
