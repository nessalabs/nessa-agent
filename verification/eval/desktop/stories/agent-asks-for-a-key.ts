import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { filesWith } from "../away-threads.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const KEY = `sk_test_${"M4deUp0nly7Key".repeat(3)}`
const NAME = "STRIPE_SECRET_KEY"

const call = (tool: string, args: object, save: string) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-secrets", tool, arguments: args },
  save,
  keepErrors: true,
})
const length = call(
  "run_with_secrets",
  { secrets: [NAME], command: `printenv ${NAME} | tr -d '\\n' | wc -c` },
  "ran",
)

export default story(
  {
    rule: "CHATSECRET-006",
    scenario: "asked-given-taken-back",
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
    const sessionId = items[0]!.sessionId
    const told = async () =>
      JSON.stringify((await owner.sessions.get({ sessionId })).messages)

    const ask = call(
      "ask_for_secret",
      { name: NAME, service: "Stripe", why: "to take test payments" },
      "asked",
    )
    await runTurn(owner, codex, sessionId, "Take payments.", [ask], "I asked.", abort)

    const card = page.locator(".workspace-agent-views [data-view]")
    await card.getByText("Stripe key", { exact: true }).waitFor()
    const beside = page.locator('[data-companion="/keys"]').first()
    await beside.waitFor()

    await codex.queueTurn({
      steps: [length, { do: "text", chunks: ["it has ${ran.stdout}"] }, { do: "end" }],
    })
    await card.getByLabel(`Key for ${NAME}`).fill(KEY)
    await card.getByRole("button", { name: "Use in this chat", exact: true }).click()
    await waitFor(
      told,
      (all) => all.includes(`it has ${KEY.length}`),
      abort,
      "the agent to run its command with the key",
    )
    await card.getByText("This chat has it", { exact: true }).waitFor()
    assert.ok((await told()).includes(`$${NAME} is ready.`))

    await beside.click()
    const big = page.locator('[data-companion-view="keys"]')
    const had = big.locator(`[data-chat-key="${NAME}"][data-given]`)
    await had.getByRole("button", { name: `More for ${NAME}` }).click()
    await page.getByRole("menuitem", { name: "Take back", exact: true }).click()
    await big.locator(`[data-chat-key="${NAME}"]:not([data-given])`).waitFor()

    const answer = await runTurn(
      owner,
      codex,
      sessionId,
      "Once more.",
      [length, { do: "text", chunks: ["now ${ran.text}. "] }],
      "Done.",
      abort,
    )
    assert.match(answer, /secret_not_here/)

    await big
      .getByRole("button", { name: `Use ${NAME} in this chat`, exact: true })
      .click()
    await had.waitFor()
    assert.ok(world.gateway)
    assert.ok(!(await told()).includes(KEY))
    assert.ok(!(await page.content()).includes(KEY))
    assert.deepEqual(filesWith(world.gateway.directory, KEY), [])
    assert.deepEqual(errors(), [])
  },
)
