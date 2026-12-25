import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { waitForCards } from "../pages/library.ts"
import { makeChannel } from "../stores.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "LIBRARY-021",
    scenario: "project-artifacts-tab",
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
    const named = randomUUID()
    const inProject = await makeChannel(owner, named)
    const elsewhere = await makeChannel(owner, randomUUID())
    for (const [channelId, name] of [
      [inProject, "inside.md"],
      [elsewhere, "outside.md"],
    ] as const) {
      const { sessionId: conversationId } = await newChat(owner, {
        sessionId: randomUUID(),
        requestId: randomUUID(),
        agent: "codex",
        projectId: channelId,
      })
      await runTurn(
        owner,
        agent,
        conversationId,
        `publish ${name}`,
        [writeFile(`outputs/${name}`, `# ${name}\n`), publish(`outputs/${name}`)],
        "published",
        abort,
      )
    }
    const projectName = `Channel ${named.slice(0, 8)}`

    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await page
      .locator(".issues-side")
      .getByText(projectName, { exact: true })
      .first()
      .click()
    await page.locator(".issues-add").first().click()
    await page.getByRole("button", { name: "Artifacts", exact: true }).click()
    await page.locator(`[data-project-artifacts]`).waitFor()
    await waitForCards(page, ["inside.md"], abort, "only the project's own artifact")
  },
)
