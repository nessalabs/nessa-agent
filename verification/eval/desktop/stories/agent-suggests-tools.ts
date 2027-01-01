import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { newChat } from "../../src/client-steps.ts"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const suggest = {
  do: "tool",
  title: "suggest_tools",
  call: {
    server: "nessa-agents",
    tool: "suggest_tools",
    arguments: {
      tools: ["services", "database"],
      why: "It has a web server and a database.",
    },
  },
}

export default story(
  {
    rule: "PROJTOOLS-009",
    scenario: "suggested-and-added",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium")
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const { items } = await owner.sessions.list({})
    assert.equal(items.length, 1, "the one chat")
    const { sessionId, projectId } = items[0]!
    assert.ok(projectId)
    assert.equal(await page.locator("[data-companion]").count(), 0)

    await runTurn(owner, codex, sessionId, "Get ready.", [suggest], "Here.", abort)
    const card = page.locator(".workspace-agent-views [data-view]")
    const before = (await owner.sessions.get({ sessionId })).messages.length
    await card.getByRole("switch", { name: "Database" }).click()
    await card.getByRole("button", { name: "Add 1", exact: true }).click()

    const services = page.locator('[data-companion-view="services"]')
    await services.getByText("No services", { exact: true }).waitFor()
    await page.keyboard.press("Escape")
    await services.waitFor({ state: "detached" })
    await card.getByText("Services added", { exact: true }).waitFor()
    const button = page.locator('[data-companion="/services"]').first()
    await button.waitFor()
    assert.equal(await page.locator("[data-companions]").count(), 0, "only the one")
    assert.equal(
      (await owner.sessions.get({ sessionId })).messages.length,
      before,
      "the answer starts no turn",
    )

    await page.reload()
    await page
      .locator(".issues-side")
      .getByText(/^Channel /)
      .first()
      .click()
    await button.waitFor()
    await card.getByText("Services added", { exact: true }).waitFor()

    const other = await newChat(owner, {
      sessionId: randomUUID(),
      requestId: randomUUID(),
      agent: codex.kind,
      projectId,
    })
    await runTurn(owner, codex, other.sessionId, "You too.", [suggest], "No.", abort)
    const said = JSON.stringify(await owner.sessions.get({ sessionId: other.sessionId }))
    assert.match(said, /asked_already/)

    const { effective, suggestion } = await waitFor(
      () => owner.projects.getProjectTool({ projectId }),
      (told) => told.suggestion?.state === "added",
      abort,
      "the answer to be kept",
    )
    assert.deepEqual([effective.services, effective.database], ["always", "helps"])
    assert.deepEqual(suggestion?.tools, ["services"])
    assert.deepEqual(errors(), [])
  },
)
