import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  giveMicrophone,
  heardIn,
  hostModel,
  microphoneIn,
  openMicrophones,
  speechModel,
} from "../pages/dictation.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"

export default story(
  {
    rule: "DICTATE-003",
    scenario: "first-press-gets-the-model",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("claude")
    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    await giveMicrophone(page)
    const other = await createChatInWindow(
      page,
      client,
      agent,
      "the other chat",
      "other ready",
      abort,
    )
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "first use",
      "first use ready",
      abort,
    )
    await speechModel(page, { kind: "missing", problem: null })
    const dock = page.locator(FOCUSED_DOCK)
    const microphone = microphoneIn(dock)
    const is = (phase: string) =>
      waitFor(
        () => microphone.getAttribute("data-dictation"),
        (shown) => shown === phase,
        abort,
        `the microphone to be ${phase}`,
      )
    const isDownloading = async () => {
      await is("getting")
      await waitFor(
        () => hostModel(page),
        (kind) => kind === "getting",
        abort,
        "the host to download the model",
      )
    }
    await chatRow(page, chatId).first().click()

    await microphone.click()
    await isDownloading()
    await dock.locator(".desktop-composer-ring").waitFor()
    await microphone.click()
    await is("idle")

    await microphone.click()
    await isDownloading()
    await speechModel(page, { kind: "missing", problem: "unreachable" })
    await is("idle")
    await page.getByText("Couldn’t get speech ready").waitFor({ timeout: 5_000 })

    await microphone.click()
    await isDownloading()
    await chatRow(page, other).first().click()
    await is("idle")
    await speechModel(page, { kind: "ready" })
    await chatRow(page, chatId).first().click()
    await is("idle")
    assert.equal(await openMicrophones(page), 0, "a late model does not start listening")

    await speechModel(page, { kind: "missing", problem: null })
    await microphone.click()
    await isDownloading()
    await speechModel(page, { kind: "ready" })
    await heardIn(dock).waitFor()
    assert.equal(await openMicrophones(page), 1)
    await dock.getByRole("button", { name: "Cancel", exact: true }).click()
    await is("idle")
    assert.equal(await openMicrophones(page), 0)
  },
)
