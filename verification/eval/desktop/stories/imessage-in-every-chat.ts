import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { sendText } from "../../src/client-steps.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { activity, AGENT, appWorld, connectApp, journaled, promptTexts } from "../apps.ts"
import { settled } from "../conversations.ts"
import { answerSetup, pressAdd } from "../pages/apps.ts"
import { madeUpMac } from "../text-messages.ts"

const APP = "imessage"
const MIA = { first: "Mia", last: "Chen", number: "+16045550142" }
const at = (minute: number) => new Date(Date.UTC(2026, 11, 30, 17, minute))

export default story(
  {
    rule: "LENT-014",
    scenario: "agent-uses-a-tool-of-an-installed-plugin",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const mac = madeUpMac(MIA, [
      { id: "m1", text: "Dinner on Friday?", at: at(1), unread: true },
      { id: "m2", text: "Yes, at seven", at: at(2), fromMe: true },
    ])
    try {
      await world.server.restart({ env: mac.env })
      const owner = await people.owner.app()
      const claude = world.agent(AGENT)
      const sessionId = randomUUID()
      await owner.sessions.create({
        sessionId,
        agent: AGENT,
        approvalMode: "auto",
      })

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
            { do: "end" },
          ],
        })
        await sendText(owner, sessionId, text)
        assert.equal(await settled(owner, sessionId, text, abort), "completed")
        const frames = (await claude.frames()).slice(from)
        return {
          told: frames.flatMap(({ frame }) => promptTexts(frame)).join("\n"),
          all: JSON.stringify(frames),
        }
      }
      const before = await turn("Hello")
      assert.doesNotMatch(before.told, /lends you tools/, "nothing is lent yet")

      const shipped = (await owner.plugins.listCatalog()).items.find(
        ({ pluginId }) => pluginId === APP,
      )
      assert.ok(shipped, "iMessage ships with Nessa")
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1400, height: 860 })
      await chooseLayout(page, "Issues")
      await openSettings(page, abort, "Plugins")
      await pressAdd(page, APP, shipped.digest)
      await page.getByText("Every chat’s agent can").waitFor()
      await page
        .locator('[data-setup-critical="messages.read.everywhere"]')
        .getByRole("switch")
        .click()
      await answerSetup(page, abort, APP, true)
      await waitFor(
        () => activity(owner, APP),
        (app) => app?.setup?.step === "live",
        abort,
        "iMessage to be set up",
      )

      const lent = await turn("What can you do now?")
      assert.match(
        lent.told,
        /imessage\/find-people, imessage\/list-talks, imessage\/list-messages\./,
      )
      const nessa = /`([^`]+) tool`/.exec(lent.told)?.[1]
      assert.ok(nessa, "the agent is told the command")

      const used = await turn(
        "When is dinner with Mia?",
        `${nessa} tool find-people '{"text":"mia"}'\n${nessa} tool ${APP}/list-messages '{"with":"Mia"}'`,
      )
      assert.doesNotMatch(used.told, /lends you tools/, "it is told once")
      for (const said of [MIA.number, "Dinner on Friday?", "Yes, at seven"])
        assert.ok(used.all.includes(said), `the agent reads ${said}`)

      await owner.plugins.setPinned(
        { pluginId: APP, sidebar: true },
        { requestId: randomUUID() },
      )
      await closeSettings(page, abort)
      await page.locator('.issues-side .issues-side-row[aria-label="iMessage"]').click()
      const app = page
        .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
        .frameLocator("iframe")
      const talk = app.getByRole("button", { name: /Mia Chen 1 unread/ })
      await talk.waitFor()
      await talk.click()
      await app.locator('[data-message="m2"]').waitFor()
      assert.match(
        (await app.locator(".entries").innerText()).replaceAll("\n", " "),
        /Dinner on Friday\? .*Yes, at seven/,
        "MESSAGES-016 a-talk-is-read",
      )

      const { credential } = await owner.plugins.issueCredential(
        { pluginId: APP },
        { requestId: randomUUID() },
      )
      const asApp = await connectApp(world, credential)
      const principal = asApp.productSession.principalId
      asApp.close()
      const asked = (await journaled(world, principal, "allowed")).flatMap(
        ({ askedBy, method }) => (askedBy === null ? [] : [{ askedBy, method }]),
      )
      assert.deepEqual(asked, [
        {
          askedBy: { sessionId, tool: `${APP}/find-people` },
          method: "messages.findPeople",
        },
        { askedBy: { sessionId, tool: `${APP}/list-messages` }, method: "messages.list" },
      ])

      await owner.plugins.uninstall({ pluginId: APP }, { requestId: randomUUID() })
      const gone = await turn(
        "And now?",
        `${nessa} tool ${APP}/find-people '{"text":"mia"}' 2>&1 || echo refused`,
      )
      assert.match(gone.told, /tools that were lent to this chat are gone/)
      assert.match(gone.all, /not_lent/)
    } finally {
      mac.remove()
    }
  },
)
