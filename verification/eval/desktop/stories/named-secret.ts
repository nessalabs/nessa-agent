import assert from "node:assert/strict"
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { filesWith } from "../away-threads.ts"
import { messageText } from "../pages/composer.ts"

const PIN = "7391"
const SAVED = `sk-proj-${"M4deUp0nly7Key".repeat(3)}`
const FOR_THIS_CHAT = `gsk_${"M4deUp0nly7KeyTw0".repeat(3)}x`
const TYPED = `sk_${"0a1b2c3d4e5f6789".repeat(3)}`
const NAME = "OPENAI_API_KEY"
const CHAT_NAME = "MY_GROQ_KEY"

const runWith = (name: string) => ({
  steps: [
    {
      do: "tool",
      title: "run_with_secrets",
      call: {
        server: "nessa-secrets",
        tool: "run_with_secrets",
        arguments: {
          secrets: [name],
          command: `printenv ${name} | tr -d '\\n' | wc -c; printenv ${name}`,
        },
      },
      save: "ran",
      keepErrors: true,
    },
    { do: "text", chunks: ["ran: ${ran.stdout}"] },
    { do: "end" },
  ],
})

export default story(
  {
    rule: "NAMEDSECRET-012",
    scenario: "a-pasted-key-becomes-a-name",
    needs: ["world.local", "world.window.chromium", "agent.mock", "fault.keyStore"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    mkdirSync(join(world.controlDir, "key-store"))
    await world.server.restart()
    const agent = world.agent("codex")
    const client = await people.owner.app()
    const window = await people.owner.window("chromium")
    const { page } = window

    const composer = page.locator("[data-composer-field]").first()
    const step = page.locator("[data-secret-step]")
    const name = step.locator("[data-secret-row]")
    const dialog = page
      .getByRole("dialog")
      .filter({ has: page.locator(".vault-dialog") })
      .last()
    const told = async () => {
      const [chat] = (await client.sessions.list()).items
      return chat
        ? JSON.stringify(
            (await client.sessions.get({ sessionId: chat.sessionId })).messages,
          )
        : ""
    }
    const says = (words: string) =>
      waitFor(told, (all) => all.includes(words), abort, `the chat to say "${words}"`)
    const gone = (what: typeof step, called: string) =>
      waitFor(
        () => what.count(),
        (count) => count === 0,
        abort,
        `${called} to close`,
      )
    const focused = (what: typeof step, called: string) =>
      waitFor(
        () => what.evaluate((field) => field === document.activeElement),
        (yes) => yes,
        abort,
        `${called} to have the focus`,
      )

    await composer.click()
    await page.keyboard.insertText(`Check the balance with ${SAVED} please`)
    await page.keyboard.press("Enter")
    await step.waitFor()
    assert.match(await step.innerText(), /This looks like an OpenAI key/)
    assert.equal(await name.inputValue(), NAME)
    await focused(name, "the key's name")
    assert.ok(!(await told()).includes("Check the balance"))

    await page.keyboard.press("Escape")
    await gone(step, "the step")
    await focused(composer, "the message")
    await page.keyboard.press("Enter")
    await focused(name, "the key's name")

    await agent.queueTurn(runWith(NAME))
    await page.keyboard.press("Enter")
    await dialog.getByLabel("Password", { exact: true }).fill(PIN)
    await dialog.getByLabel("Password again", { exact: true }).fill(PIN)
    await dialog.getByRole("button", { name: "Create vault", exact: true }).click()
    const code = await dialog.locator("[data-recovery-code]").innerText()
    await dialog.getByRole("button", { name: "I’ve saved it", exact: true }).click()
    await dialog.getByLabel("Recovery code", { exact: true }).fill(code)
    await dialog.getByRole("button", { name: "Confirm", exact: true }).click()
    await gone(dialog, "the vault")
    await gone(step, "the step")
    await says(`Check the balance with $${NAME} please`)
    await says(`${SAVED.length}`)
    await says("***")

    await composer.click()
    await page.keyboard.insertText(`And this one: ${FOR_THIS_CHAT}`)
    await page.keyboard.press("Enter")
    await name.fill("my groq key")
    assert.equal(await name.inputValue(), CHAT_NAME)
    await agent.queueTurn(runWith(CHAT_NAME))
    await step.getByRole("button", { name: "Use in this chat", exact: true }).click()
    await gone(step, "the step")
    await says(`And this one: $${CHAT_NAME}`)
    await says(`${FOR_THIS_CHAT.length}`)

    const pick = (what: string) => page.locator(`[data-secret-pick="${what}"]`)
    await composer.click()
    await page.keyboard.type("Not @zz")
    await page.keyboard.press("Escape")
    await page.keyboard.press("Backspace")
    await page.keyboard.press("Backspace")
    await page.waitForTimeout(200)
    assert.equal(await step.count(), 0)
    await page.keyboard.press("ControlOrMeta+a")
    await page.keyboard.press("Backspace")
    await page.keyboard.type("Look again with @")
    await pick(NAME).waitFor()
    await pick("new").waitFor()
    await page.keyboard.type("zz")
    await gone(step, "the list when nothing fits")
    await page.keyboard.press("Backspace")
    await page.keyboard.press("Backspace")
    await page.keyboard.type("opkey")
    await pick(NAME).waitFor()
    await gone(pick("new"), "what does not fit")
    await pick(NAME).click()
    await gone(step, "the list")
    await agent.queueTurn(runWith(NAME))
    await page.keyboard.press("End")
    await page.keyboard.type("now")
    await page.keyboard.press("Enter")
    await says(`Look again with $${NAME} now`)
    const sent = page.locator(".workspace-bubble").filter({ hasText: "Look again" })
    await sent.locator(`[data-key-pill="${NAME}"]`).waitFor()
    assert.equal(await sent.textContent(), `Look again with ${NAME} now`)

    await page.keyboard.type("Speak with @vault")
    await pick("new").waitFor()
    await page.keyboard.press("ArrowUp")
    await page.keyboard.press("Enter")
    const paste = step.locator("[data-secret-key]")
    await focused(paste, "the key's field")
    await page.keyboard.press("Enter")
    await focused(paste, "the key's field after a refusal")
    await page.keyboard.type(TYPED)
    assert.equal(await paste.inputValue(), TYPED)
    await name.fill("")
    await page.keyboard.press("Enter")
    await focused(name, "the name after a refusal")
    await page.keyboard.type("elevenlabs key")
    assert.equal(await name.inputValue(), "ELEVENLABS_KEY")
    await page.keyboard.press("Enter")
    await gone(step, "the step")
    await focused(composer, "the message")
    await waitFor(
      () => messageText(composer),
      (text) => text.includes("Speak with $ELEVENLABS_KEY"),
      abort,
      "the new key's name to be in the message",
    )
    assert.ok(!(await told()).includes("Speak with"))

    assert.ok(world.gateway)
    for (const key of [SAVED, TYPED, FOR_THIS_CHAT]) {
      assert.ok(!(await told()).includes(key))
      assert.ok(!(await page.content()).includes(key))
      assert.deepEqual(filesWith(world.gateway.directory, key), [])
    }

    await openSettings(page, abort, "Security")
    const row = (called: string) => page.locator(`[data-saved-key="${called}"]`)
    await row(CHAT_NAME).waitFor()
    await row(NAME)
      .getByRole("button", { name: `Delete ${NAME}`, exact: true })
      .click()
    await page.locator('[data-saved-key-action="confirm"]').click()
    await gone(row(NAME), "the deleted key's row")
    assert.deepEqual(
      (await client.account.listSecrets()).items.map((one) => one.name),
      [CHAT_NAME, "ELEVENLABS_KEY"],
    )
    assert.deepEqual(window.errors(), [])
  },
)
