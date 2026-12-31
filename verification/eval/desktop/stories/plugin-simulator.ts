import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, connectApp, installPackage, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { SIMULATORS_AUDIT, type AuditRecord } from "../records/audit.ts"
import { PHONE, standInPhone } from "../simulators.ts"

const APP = "bench-phone"
const RIGHTS = [
  "sessions.change.everywhere",
  "sessions.read.everywhere",
  "simulators.change.everywhere",
]
const TOOLS = [
  {
    name: "look",
    description: "Read what is on the phone's screen",
    call: { method: "simulators.getScreen", at: "simulatorId" },
  },
  {
    name: "tap",
    description: "Tap something on the phone",
    call: { method: "simulators.tap", at: "simulatorId" },
    input: { elementId: { type: "string", description: "From look" } },
  },
]

export default story(
  {
    rule: "SIM-013",
    scenario: "agent-taps-through-a-plugin",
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
    const phone = standInPhone()
    try {
      await world.server.restart({ env: phone.env })
      const owner = await people.owner.app()
      const claude = world.agent(AGENT)
      await installPackage(owner, APP, (manifest) => ({
        ...manifest,
        requestedCapabilities: RIGHTS,
        views: [
          { id: "home", title: "Bench phone", places: ["sidebar"] },
          { id: "phone", title: "Phone", places: ["focus"], tools: TOOLS },
        ],
      }))
      const { app: reader } = await installedApp(world, owner, "reader", [
        "simulators.read.everywhere",
      ])
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      const turn = async (text: string, script?: string) => {
        const run = { do: "run", title: "Shell", script, save: "ran" } as const
        await claude.queueTurn({
          steps: [
            ...(script === undefined
              ? []
              : [
                  { ...run, script },
                  { do: "text" as const, chunks: ["${ran.stdout}"] },
                ]),
            { do: "text", chunks: ["Done."] },
            { do: "end" },
          ],
        })
        await page
          .locator("article[data-pane-key] [data-composer-field]:visible")
          .first()
          .click()
        await page.keyboard.type(text)
        await page.keyboard.press("Enter")
        const chats = await waitFor(
          async () => (await owner.sessions.list()).items,
          (items) => items.length === 1,
          abort,
          "the chat that was typed in",
        )
        const sessionId = chats[0]?.sessionId ?? ""
        assert.equal(await settled(owner, sessionId, text, abort), "completed")
        const { messages } = await owner.sessions.get({ sessionId })
        const said = messages.flatMap(({ parts }) => parts ?? []).map(({ text }) => text)
        return { sessionId, said: said.join("\n") }
      }
      const { sessionId } = await turn("Hello")

      const simulatorId = PHONE
      const listed = await reader.simulators.list()
      const told = {
        simulatorId,
        name: "iPhone 17",
        system: "iOS 26.2",
        power: "off",
        model: { name: "iPhone 17", width: 1206, height: 2622, folds: false },
      }
      assert.deepEqual(listed, { items: [told], complete: true })
      const starts = { requestId: randomUUID() }
      assert.equal(
        await refusal(reader.simulators.start({ simulatorId }, starts)),
        "not_allowed",
      )
      const issued = await owner.plugins.issueCredential(
        { pluginId: APP },
        { requestId: randomUUID() },
      )
      const app = await connectApp(world, issued.credential)
      assert.equal(
        await refusal(app.simulators.getScreen({ simulatorId })),
        "simulator_off",
      )
      await app.simulators.start({ simulatorId }, { requestId: randomUUID() })
      await app.sessions.setCompanion(
        { sessionId, view: "phone", at: simulatorId, title: "iPhone 17" },
        { requestId: randomUUID() },
      )
      await page.locator(`[data-companion="${APP}/phone"]`).waitFor()

      const before = (await claude.frames()).length
      await turn("What do you have?")
      const asked = JSON.stringify((await claude.frames()).slice(before))
      const nessa = /`([^`]+) tool`/.exec(asked)?.[1]
      assert.ok(nessa, "the agent is told the command")
      const { said } = await turn(
        "Open General",
        [
          `shown=$(${nessa} tool ${APP}/look)`,
          `echo "$shown"`,
          `id=$(echo "$shown" | tr '{' '\\n' | grep '"General"' | sed 's/.*"elementId":"\\([^"]*\\)".*/\\1/')`,
          `${nessa} tool ${APP}/tap "{\\"elementId\\":\\"$id\\"}" > /dev/null && echo tapped`,
          `gone="$id"9`,
          `${nessa} tool ${APP}/tap "{\\"elementId\\":\\"$gone\\"}" 2>&1 || echo refused`,
        ].join("\n"),
      )
      assert.match(said, /"label":"General"/)
      assert.match(said, /\ntapped\n/)
      assert.match(said, /simulator_element_gone[^\n]*\nrefused/)
      assert.deepEqual(
        phone.did().map(({ type, x, y }) => [type, x, y]),
        [
          ["begin", 0.5, 0.275],
          ["end", 0.5, 0.275],
        ],
      )

      const plugin = app.productSession.principalId
      await app.simulators.stop({ simulatorId }, { requestId: randomUUID() })
      const after = await reader.simulators.list()
      assert.equal(after.items[0]?.power, "off")
      const records = await world.records.read<AuditRecord>(SIMULATORS_AUDIT)
      const recorded = ({ value }: { value: AuditRecord }) =>
        JSON.stringify([value.asked, value.end ?? null, value.initiator])
      const by = { kind: "principal", principalId: plugin }
      assert.deepEqual(
        records.map(recorded).toSorted(),
        ["off", "on"]
          .flatMap((power) => [null, { after: power }].map((end) => [power, end, by]))
          .map((record) => JSON.stringify(record))
          .toSorted(),
      )
      app.close()
      reader.close()
    } finally {
      phone.remove()
    }
  },
)
