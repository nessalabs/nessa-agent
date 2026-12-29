import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation } from "../../turns/turns.ts"
import { chatWith } from "../away-threads.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const BOX_MS = 150_000
const TITLE = "Begin on this computer."
const THERE = "Do this on the box."
const HOME_AGAIN = "Do this at home again."
const DETAILS = '[data-chat-details-card][data-state="open"]'
const PLACE = `${DETAILS} [data-chat-place]`

async function openDetails(page: Page) {
  if ((await page.locator(DETAILS).count()) === 0)
    await page.locator("[data-chat-context-button]").first().click()
  await page.locator(PLACE).waitFor()
}

async function pick(page: Page, to: "here" | "cloud") {
  await openDetails(page)
  await page.locator(`${PLACE} [data-chat-place-open]`).click()
  await page.locator(`${PLACE} [data-chat-place-choice="${to}"]`).click()
}

const rowOf = (page: Page, sessionId: string) =>
  page.locator(`[data-session-row$="${sessionId}"]`)

async function shownPlace(page: Page, sessionId: string) {
  const place = page.locator(PLACE)
  return {
    at: await place.getAttribute("data-chat-place"),
    doing: await place.getAttribute("data-chat-place-doing"),
    note: await place.locator("[data-chat-place-note]").innerText(),
    signs: await rowOf(page, sessionId).locator("[data-cloud-sign]").count(),
    rows: await rowOf(page, sessionId).count(),
  }
}

async function say(page: Page, text: string) {
  await page.getByRole("textbox", { name: "Message" }).first().fill(text)
  await page.getByRole("button", { name: "Send" }).first().click()
}

export default story(
  {
    rule: "CHATMOVE-013",
    scenario: "a-person-moves-a-chat-there-and-back",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const { abort, people } = context
    const cloud = pretendBoxCloud(context.world.gateway.namespace, {
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    })
    try {
      const { claude, client } = await chatWith(context, cloud.environment, {
        machineIdleSeconds: 60,
      })
      const { conversationId: sessionId } = await seedConversation(
        client,
        (turn) => claude.queueTurn(turn),
        "claude",
        TITLE,
        abort,
        "auto",
      )
      const windowHandle = await people.owner.window("chromium", { host: "desktop" })
      const { page } = windowHandle
      await page.setViewportSize({ width: 1280, height: 860 })
      await rowOf(page, sessionId).first().click()

      const settledAt = (at: "here" | "cloud") =>
        waitFor(
          () => shownPlace(page, sessionId),
          (place) => place.at === at && place.doing === null,
          AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)]),
          `the chat to be shown as settled at ${at}`,
        )
      const reads = (text: string) =>
        waitFor(
          () => page.locator("[data-pane-key]").getByText(text).count(),
          (count) => count > 0,
          AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)]),
          `to read ${text}`,
        )

      await openDetails(page)
      assert.deepEqual(await shownPlace(page, sessionId), {
        at: "here",
        doing: null,
        note: "",
        signs: 0,
        rows: 1,
      })
      const noteReads = (words: RegExp) =>
        waitFor(
          () => page.locator(`${PLACE} [data-chat-place-note]`).innerText(),
          (note) => words.test(note),
          AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)]),
          `the note to read ${words}`,
        )
      const button = (name: string) => page.locator(PLACE).getByRole("button", { name })
      cloud.release("unpublished")
      await pick(page, "cloud")
      await noteReads(/No machine was made/)
      assert.equal(await button("See boxes").count(), 0)
      assert.deepEqual(cloud.machines(), [])

      cloud.release("broken")
      await button("Try again").click()
      await noteReads(/machine is there and costs money/)
      assert.equal(cloud.machines().length, 1)
      await button("See boxes").click()
      const box = page.locator('[data-cloud-box-state="setting_up"]')
      await box.waitFor()
      await box.getByRole("button").first().click()
      await page.getByRole("menuitem", { name: "Delete box" }).waitFor()
      await page.keyboard.press("Escape")
      await page.getByRole("button", { name: "Back to nessa Studio" }).click()

      cloud.release("published")
      await openDetails(page)
      await button("Try again").click()
      await waitFor(
        () => shownPlace(page, sessionId),
        (place) => place.at === "cloud" && place.doing !== null,
        abort,
        "the move to show its step",
      )
      const there = await settledAt("cloud")
      assert.deepEqual([there.signs, there.rows], [1, 1])

      await claude.queueTurn({
        steps: [
          { do: "write", path: "made.txt", text: "made there" },
          { do: "text", chunks: ["Done on the box."] },
          { do: "end" },
        ],
      })
      await say(page, THERE)
      await reads("Done on the box.")
      assert.equal(cloud.machines().length, 1)

      await pick(page, "here")
      const back = await settledAt("here")
      assert.deepEqual([back.signs, back.rows], [0, 1])
      await reads("Done on the box.")

      await claude.queueTurn({
        steps: [
          { do: "run", title: "Look", script: "cat made.txt", save: "seen" },
          { do: "text", chunks: ["It holds: ${seen.stdout}"] },
          { do: "end" },
        ],
      })
      await say(page, HOME_AGAIN)
      await reads("It holds: made there")
      const unexpected = windowHandle
        .errors()
        .filter((error) => !/Git 2\.44 or newer|failed at box/.test(error))
      assert.deepEqual(unexpected, [])
    } finally {
      await cloud.close()
    }
  },
)
