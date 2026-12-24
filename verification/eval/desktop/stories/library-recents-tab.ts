import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { openLibrary, waitForCards } from "../pages/library.ts"
import { makeChannel } from "../stores.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "LIBRARY-025",
    scenario: "library-recents-tab",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.list",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const channelId = await makeChannel(owner, randomUUID())
    const { sessionId: chat } = await newChat(owner, {
      sessionId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      projectId: channelId,
    })
    for (const name of ["plan.md", "notes.md"]) {
      await runTurn(
        owner,
        agent,
        chat,
        `publish ${name}`,
        [writeFile(`outputs/${name}`, `# ${name}\n`), publish(`outputs/${name}`)],
        "published",
        abort,
      )
    }

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await openLibrary(page)
    assert.equal(
      await page.getByRole("tab", { selected: true }).innerText(),
      "Recents",
      "the Library opens on Recents",
    )
    await waitForCards(page, ["notes.md", "plan.md"], abort, "nothing opened yet")
    assert.match(
      await page.locator('[data-library-card="plan.md"] .library-card-meta').innerText(),
      /Updated /,
      "a row nobody opened says when it was published",
    )

    await page.locator('[data-library-card="plan.md"] .library-card-open').click()
    await page.locator("[data-artifact-view]").first().waitFor()
    const marked = await waitFor(
      () => libraryRows(owner, { sort: "recent" }),
      (read) => read.rows[0]?.name === "plan.md" && read.rows[0].openedAtMs !== undefined,
      abort,
      "the focus view told the gateway the plan was opened",
    )
    assert.ok(marked.rows[0]?.recentAtMs !== undefined, "a recent row carries its place")

    await page.keyboard.press("Escape")
    await page.locator("[data-artifact-view]").first().waitFor({ state: "detached" })
    await openLibrary(page)
    await waitForCards(
      page,
      ["plan.md", "notes.md"],
      abort,
      "the opened plan comes first",
    )
    assert.match(
      await page.locator('[data-library-card="plan.md"] .library-card-meta').innerText(),
      /Opened /,
      "the opened row says when it was opened",
    )

    await page.getByRole("tab", { name: "Artifacts", exact: true }).click()
    await waitForCards(
      page,
      ["notes.md", "plan.md"],
      abort,
      "Artifacts stays newest first; an open does not move it",
    )
  },
)
