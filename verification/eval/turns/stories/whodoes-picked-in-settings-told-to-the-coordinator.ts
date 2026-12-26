import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { makeChannel, sendFromHome } from "../pages/channels.ts"
import { openChat, pickModel } from "../pages/chat.ts"
import { STEP_MS, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const LIST = "Who does what in this project"

export default story(
  {
    rule: "WHODOES-007",
    scenario: "picked-in-settings-told-to-the-main-agent",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served !== undefined)
    const codexHome = join(served.directory, "home", ".codex")
    mkdirSync(codexHome, { recursive: true })
    writeFileSync(
      join(codexHome, "auth.json"),
      JSON.stringify({ tokens: { token: "signed-in" } }),
    )
    const agentsRead = new URL("/onboarding/agents", served.url).href
    await waitFor(
      async () => {
        const response = await fetch(agentsRead, {
          headers: { accept: "application/json" },
        })
        if (response.status !== 200) return []
        const { agents } = (await response.json()) as {
          agents: readonly { readonly id: string; readonly readiness: string }[]
        }
        return agents.filter((each) => each.readiness === "ready").map((each) => each.id)
      },
      (ready) => ready.includes("codex") && ready.includes("claude"),
      abort,
      "both agents to be signed in",
    )
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const { page } = window
    const made = await makeChannel(page, client, { name: "Who does what" }, abort)
    const mainId = made.coordinatorSessionId
    assert.ok(typeof mainId === "string")
    const main = world.agent(made.agent === "codex" ? "codex" : "claude")

    const sheet = page.locator("[data-channel-settings]")
    const openProject = async () => {
      await page
        .locator(".workspace-sidebar nav")
        .getByText(made.name, { exact: true })
        .first()
        .hover({ timeout: STEP_MS })
      await page
        .locator(`[data-channel-settings-open="${made.projectId}"]`)
        .click({ timeout: STEP_MS })
      await sheet.waitFor({ state: "visible", timeout: STEP_MS })
    }
    const closeProject = async () => {
      await page.keyboard.press("Escape")
      await sheet.waitFor({ state: "detached", timeout: STEP_MS })
    }
    const stepsTab = sheet.locator('[data-channel-settings-tab="steps"]')

    await openProject()
    assert.equal(await stepsTab.count(), 0, "Simple mode lists no steps")
    await closeProject()

    await main.queueTurn({
      steps: [{ do: "text", chunks: ["SYS=", "${session.systemPrompt}"] }, { do: "end" }],
    })
    const first = "hello main agent"
    assert.equal(await sendFromHome(page, client, first, abort), mainId)
    const started = await waitForTurn(
      client,
      mainId,
      new Set(),
      first,
      abort,
      "the main agent's first turn",
    )
    const { steps: suggested } = await client.projects.getStepAgent({
      projectId: made.projectId,
    })
    const review = suggested.find((each) => each.step === "work_review")?.suggested
    const work = suggested.find((each) => each.step === "work")?.suggested
    assert.ok(review && work)
    assert.notEqual(review.agent, work.agent, "the other company checks the work")
    assert.ok(replyText(started.turn).includes(LIST), "the first instructions name them")
    assert.ok(replyText(started.turn).includes(review.model))

    const target = (await client.agents.list()).items
      .find((each) => each.agent === work.agent)
      ?.models.find((model) => model.modelId !== work.model)
    assert.ok(target, "the working agent has a second model to pick")

    await advancedMode(page, abort)
    await closeSettings(page, abort)
    await openProject()
    await stepsTab.click({ timeout: STEP_MS })
    const row = sheet.locator('[data-step-agent="work_review"]')
    await row.waitFor({ state: "visible", timeout: STEP_MS })
    await pickModel(page, row, target.displayName)
    await waitFor(
      () => client.projects.getStepAgent({ projectId: made.projectId }),
      ({ steps }) =>
        steps.find((each) => each.step === "work_review")?.used?.model === target.modelId,
      abort,
      "the gateway to keep the pick",
    )
    await sheet
      .locator("[data-step-agents-suggested]")
      .waitFor({ state: "visible", timeout: STEP_MS })
    await closeProject()

    const dock = await openChat(page, mainId)
    const says = async (text: string) => {
      await main.queueTurn({
        steps: [{ do: "text", chunks: ["CARRIED=", "${prompt.text}"] }, { do: "end" }],
      })
      const seen = await sendFromDock(client, mainId, dock, text)
      const { turn } = await waitForTurn(client, mainId, seen, text, abort, text)
      return replyText(turn)
    }
    const told = await says("next message after the change")
    assert.ok(told.includes(LIST), "the next turn carries the new list")
    assert.ok(told.includes(target.modelId))
    assert.equal((await says("one more message")).includes(LIST), false, "told once")

    await openProject()
    await stepsTab.click({ timeout: STEP_MS })
    await sheet.locator("[data-step-agents-suggested]").click({ timeout: STEP_MS })
    await waitFor(
      () => client.projects.getStepAgent({ projectId: made.projectId }),
      ({ steps }) => steps.every((each) => each.picked === undefined),
      abort,
      "one press to take the picks back",
    )
    assert.deepEqual(window.errors(), [])
  },
)
