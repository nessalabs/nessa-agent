import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { newChat, sendText } from "../../src/client-steps.ts"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import { settled } from "../conversations.ts"
import { cardOf, cardRow, restOn } from "../chat-cards.ts"

const BRANCH = "claude/ring-the-bell"

export default story(
  {
    rule: "CHATCARD-004",
    scenario: "chat-card-of-a-repository",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    assert.ok(world.gateway)
    const folder = join(world.gateway.directory, "workspace")
    const git = (...args: readonly string[]) => {
      const ran = systemProcesses().run(
        "git",
        ["-C", folder, "-c", "user.name=T", "-c", "user.email=t@example.com", ...args],
        { PATH: process.env.PATH ?? "", HOME: folder },
        `eval-chat-card-${world.id}`,
      )
      assert.equal(ran.status, 0, `git ${args.join(" ")}: ${ran.stderr}`)
    }
    git("init", "-q", "-b", "main")
    writeFileSync(join(folder, "bell.txt"), "ding\n")
    git("add", ".")
    git("commit", "-qm", "First")
    git("remote", "add", "origin", "https://github.com/example/bells.git")
    git("switch", "-qc", BRANCH)

    const say = async (sessionId: string, text: string) => {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Done."] }, { do: "end" }],
      })
      await sendText(client, sessionId, text)
      assert.equal(await settled(client, sessionId, text, abort), "completed")
    }
    const { sessionId } = await newChat(client, { agent: "codex" })
    await say(sessionId, "ring the bell")
    writeFileSync(join(folder, "bell.txt"), "ding\ndong\n")

    const { page } = await people.owner.window("chromium")
    const row = `[data-chat-card="${sessionId}"]`
    await page.locator(row).first().waitFor({ timeout: 15_000 })
    const rowSays = (kind: string, words: string) =>
      waitFor(
        () => cardRow(page, kind).allInnerTexts(),
        (texts) => texts.some((text) => text.includes(words)),
        abort,
        `"${words}" on the ${kind} row`,
      )
    await restOn(page, row, "ring the bell", abort)
    const [list, card] = await Promise.all([
      page.locator(row).first().boundingBox(),
      cardOf(page).boundingBox(),
    ])
    assert.ok(list && card && card.x >= list.x + list.width, "beside the chat list")
    await rowSays("changed", "1 file changed")
    assert.equal(await cardRow(page, "code").count(), 0, "Simple mode names no branch")

    await advancedMode(page, abort)
    await closeSettings(page, abort)
    await page.mouse.move(900, 500)
    await cardOf(page).waitFor({ state: "detached" })
    await restOn(page, row, "ring the bell", abort)
    await rowSays("code", BRANCH)
    await rowSays("connect", "Connect GitHub")
    await cardRow(page, "code").getByRole("button").first().click()
    const changes = page.getByRole("dialog", { name: "Changes" })
    await changes.getByText("0/1", { exact: true }).waitFor()
    assert.equal(await cardOf(page).count(), 0, "the card goes when a row is used")
    await page.keyboard.press("Escape")
    await changes.waitFor({ state: "detached" })
    await page.mouse.move(900, 500)
    await restOn(page, row, "ring the bell", abort)
    await cardRow(page, "connect").getByRole("button").click()
    await page.locator(settingsPanel).waitFor()
    assert.equal(await cardOf(page).count(), 0, "the card goes when a row is used")

    await say(sessionId, "and once more")
  },
)
