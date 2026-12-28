import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, openPagePlugin } from "../apps.ts"
import { runTurn } from "../artifacts.ts"
import { settled } from "../conversations.ts"
import { PHONE, standInPhone } from "../simulators.ts"

const APP = "bench-phone"
const PAGE = `<!doctype html><title>Bench phone</title>
<button>Start</button><output id="packets"></output><output id="arrow"></output><p></p>
<script>
const { client, onContext, open } = window.nessa
const show = (id, text) => { document.getElementById(id).textContent = text }
const failed = (cause) => { document.querySelector("p").textContent = String(cause) }
const id = () => ({ requestId: crypto.randomUUID() })
let projectId
const picture = async (simulatorId) => {
  const { ticket } = await client.simulators.watch({ simulatorId })
  let count = 0
  client.live.open(ticket, {
    packet: () => show("packets", String(++count)),
    ended: failed,
  })
}
const arrow = async (sessionId) => {
  for await (const { changes } of client.sessions.followView(sessionId)) {
    const own = changes.at(-1)?.view.companions?.find(({ pluginId }) => pluginId === "${APP}")
    if (!own?.lastUse) continue
    const { tool, sent } = own.lastUse
    show("arrow", [tool, ...sent.map(({ name, value }) => name + "=" + value)].join(" "))
  }
}
const opened = async (sessionId, left) => {
  try { await open({ kind: "session", sessionId }) } catch (cause) {
    if (!String(cause).includes("not_found") || left === 0) throw cause
    await new Promise((next) => setTimeout(next, 200))
    await opened(sessionId, left - 1)
  }
}
let isShown = false
onContext((context) => {
  projectId = context.projectId
  if (context.place !== "focus" || isShown) return
  isShown = true
  picture(context.at).catch(failed)
  arrow(context.sessionId).catch(failed)
})
document.querySelector("button").onclick = async () => {
  try {
    const sessionId = crypto.randomUUID()
    const simulatorId = "${PHONE}"
    await client.sessions.create({ sessionId, agent: "${AGENT}", projectId, approvalMode: "auto" })
    await client.simulators.start({ simulatorId }, id())
    await client.sessions.setCompanion({ sessionId, view: "phone", at: simulatorId, title: "Bench iPhone" }, id())
    await client.sessions.send({ sessionId, turnId: crypto.randomUUID(), text: "Watch the phone", attachments: [], files: [] })
    await opened(sessionId, 50)
  } catch (cause) { failed(cause) }
}
</script>`

const spot = (name: string) => ({
  type: "integer",
  description: `Where, from 0 to 10000`,
  as: `spot.${name}`,
})

export default story(
  {
    rule: "LENT-012",
    scenario: "plugins-own-simulator",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const phone = standInPhone()
    try {
      await world.server.restart({ env: phone.env })
      const owner = await people.owner.app()
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      const home = await openPagePlugin(owner, page, {
        appId: APP,
        title: "Bench phone",
        html: PAGE,
        rights: [
          "sessions.change.everywhere",
          "sessions.read.everywhere",
          "simulators.change.everywhere",
          "window.change",
        ],
        views: [
          {
            id: "phone",
            title: "Phone",
            places: ["focus"],
            tools: [
              {
                name: "tap",
                description: "Tap a place on the phone",
                call: { method: "simulators.tap", at: "simulatorId" },
                input: { x: spot("x"), y: spot("y") },
              },
            ],
          },
        ],
      })
      await home.getByRole("button", { name: "Start" }).click()
      const beside = page.locator(`[data-companion="${APP}/phone"]`)
      await waitFor(
        async () => (await beside.isVisible()) || (await home.locator("p").textContent()),
        Boolean,
        abort,
        "the phone to stand beside the chat",
      )
      await beside.click()
      const big = page
        .locator('[data-companion-view="phone"]')
        .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
        .frameLocator("iframe")
      await waitFor(
        async () => ({
          packets: Number(await big.locator("#packets").textContent()),
          failed: await big.locator("p").textContent(),
        }),
        ({ packets, failed }) => packets >= 5 || Boolean(failed),
        abort,
        "the picture to come to the plugin's view",
      )
      assert.equal(await big.locator("p").textContent(), "")

      const chat = (await owner.sessions.list()).items[0]?.sessionId ?? ""
      const claude = world.agent(AGENT)
      assert.equal(await settled(owner, chat, "Watch the phone", abort), "completed")
      await runTurn(owner, claude, chat, "What is here?", [], "A phone.", abort)
      const told = JSON.stringify(await claude.frames())
      const nessa = /`([^`]+) tool`/.exec(told)?.[1]
      assert.ok(nessa, "the agent is told the command")
      const script = `${nessa} tool ${APP}/tap '{"x":5000,"y":2500}' > /dev/null && echo tapped`
      const steps = [
        { do: "run", title: "Shell", script, save: "ran" },
        { do: "text", chunks: ["${ran.stdout}"] },
      ]
      const said = await runTurn(owner, claude, chat, "Tap it", steps, "Done.", abort)
      assert.match(said, /tapped/)
      await waitFor(
        () => big.locator("#arrow").textContent(),
        (text) => text === "tap x=5000 y=2500",
        abort,
        "the plugin's view to be told where the agent tapped",
      )
      const touches = phone.did().filter(({ input }) => input === 3)
      assert.deepEqual(
        touches.map(({ type, x, y }) => [type, x, y]),
        [
          ["begin", 0.5, 0.25],
          ["end", 0.5, 0.25],
        ],
      )
    } finally {
      phone.remove()
    }
  },
)
