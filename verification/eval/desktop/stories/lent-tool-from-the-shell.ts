import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, connectApp, installPackage, journaled } from "../apps.ts"
import { settled } from "../conversations.ts"

const APP = "bench-camera"
const RIGHTS = ["sessions.change", "sessions.read", "records.change", "records.read"]
const TITLE = "Bench camera"
const SHELF = "shelf/2"

const TOOLS = [
  {
    name: "set",
    description: "Set the shelf's temperature",
    call: { method: "records.set", at: "key" },
    input: { json: { type: "string", description: "Degrees" } },
  },
  {
    name: "look",
    description: "Read the shelf's temperature",
    call: { method: "records.get", at: "key" },
  },
]

type Frame = {
  readonly method?: string
  readonly params?: {
    readonly prompt?: readonly { readonly text?: string }[]
    readonly update?: {
      readonly sessionUpdate?: string
      readonly content?: { readonly text?: string }
    }
  }
}

export default story(
  {
    rule: "LENT-008",
    scenario: "agent-uses-a-lent-tool",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "records.read",
    ],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const claude = world.agent(AGENT)
    await installPackage(owner, APP, (manifest) => ({
      ...manifest,
      requestedCapabilities: RIGHTS,
      views: [
        { id: "home", title: TITLE, places: ["sidebar"] },
        { id: "camera", title: "Camera", places: ["focus"], tools: TOOLS },
      ],
    }))
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: randomUUID() },
    )
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await page.locator(".issues-side").getByText(TITLE, { exact: true }).first().click()
    await page.getByRole("button", { name: "Add", exact: true }).click()
    await page.locator(".project-new-tab-tile").filter({ hasText: "New chat" }).click()
    const type = async (text: string) => {
      await page
        .locator("article[data-pane-key] [data-composer-field]:visible")
        .first()
        .click()
      await page.keyboard.type(text)
      await page.keyboard.press("Enter")
    }

    const started = async (text: string) => {
      const chats = await waitFor(
        async () => (await owner.sessions.list()).items,
        (items) => items.length === 1,
        abort,
        `the chat ${JSON.stringify(text)} was typed in`,
      )
      return chats[0]?.sessionId ?? ""
    }

    const turn = async (text: string, script?: string) => {
      const from = (await claude.frames()).length
      await claude.queueTurn({
        steps: [
          ...(script === undefined
            ? []
            : [
                { do: "run", title: "Shell", script, save: "ran" },
                { do: "text", chunks: ["${ran.stdout}"] },
              ]),
          { do: "text", chunks: ["Done."] },
          { do: "end" },
        ],
      })
      await type(text)
      const chat = await started(text)
      assert.equal(await settled(owner, chat, text, abort), "completed")
      const frames = (await claude.frames()).slice(from)
      const each = frames.map(({ frame }) => frame as Frame)
      const asked = each
        .filter(({ method }) => method === "session/prompt")
        .flatMap(({ params }) => params?.prompt ?? [])
      const said = each
        .map(({ params }) => params?.update)
        .filter((update) => update?.sessionUpdate === "agent_message_chunk")
      return {
        chat,
        told: asked.map(({ text }) => text ?? "").join("\n"),
        said: said.map((update) => update?.content?.text ?? "").join(""),
      }
    }

    const before = await turn("Hello")
    assert.doesNotMatch(before.told, /lends you tools/, "nothing is lent yet")
    const { chat } = before
    const issued = await owner.plugins.issueCredential(
      { pluginId: APP },
      { requestId: randomUUID() },
    )
    const app = await connectApp(world, issued.credential)
    const plugin = app.productSession.principalId
    await app.sessions.setCompanion(
      { sessionId: chat, view: "camera", at: SHELF, title: "Incubator" },
      { requestId: randomUUID() },
    )
    app.close()
    await page.locator(`[data-companion="${APP}/camera"]`).waitFor()

    const first = await turn("What is beside us?")
    assert.match(first.told, /bench-camera\/set, bench-camera\/look\./)
    const nessa = /`([^`]+) tool`/.exec(first.told)?.[1]
    assert.ok(nessa, "the agent is told the command")

    const used = await turn(
      "Cool the shelf",
      [
        `${nessa} tool`,
        `${nessa} tool ${APP}/set '{"json":"4"}' > /dev/null && echo set`,
        `${nessa} tool ${APP}/look`,
        `${nessa} tool ${APP}/set '{"key":"shelf/3","json":"5"}' 2>&1 || echo refused`,
        `env -u NESSA_TOOL_PASS ${nessa} tool 2>&1 || echo outside`,
      ].join("\n"),
    )
    assert.doesNotMatch(used.told, /lends you tools/, "it is told once")
    assert.match(
      used.said,
      /^bench-camera\/set {2}Set the shelf's temperature\nbench-camera\/look {2}Read/,
    )
    assert.match(used.said, /\nset\n\{.*"json":"4".*\}\n/)
    assert.match(used.said, /invalid_input: the tool takes no `key`\nrefused\n/)
    assert.match(used.said, /works only in a shell[^\n]*\noutside\n/)

    const asks = (await journaled(world, plugin, "allowed")).flatMap(
      ({ app: facts, method }) => {
        const { askedBy } = facts as { readonly askedBy: unknown }
        return askedBy === null ? [] : [{ askedBy, method }]
      },
    )
    assert.deepEqual(asks, [
      { askedBy: { sessionId: chat, tool: `${APP}/set` }, method: "records.set" },
      { askedBy: { sessionId: chat, tool: `${APP}/look` }, method: "records.get" },
    ])

    await owner.plugins.setPermission(
      { pluginId: APP, permission: "sessions.change", on: false },
      { requestId: randomUUID() },
    )
    const gone = await turn("And now?", `${nessa} tool ${APP}/look 2>&1 || echo refused`)
    assert.match(gone.told, /tools that were lent to this chat are gone/)
    assert.match(gone.said, /not_lent: [^\n]*\nrefused\n/)
  },
)
