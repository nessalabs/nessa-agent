import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, openPagePlugin } from "../apps.ts"
import { PHONE, standInPhone } from "../simulators.ts"

const PAGE = `<!doctype html><title>Watcher</title>
<ol></ol><p></p>
<script>
const { client, refusal } = window.nessa
const list = document.querySelector("ol")
const note = (text) => { document.querySelector("p").textContent = text }
const id = () => crypto.randomUUID?.() ?? String(Math.random())
const watch = async () => {
  const simulatorId = ${JSON.stringify(PHONE)}
  await client.simulators.start({ simulatorId }, { requestId: id() })
  const { ticket } = await client.simulators.watch({ simulatorId })
  let count = 0
  client.live.open(ticket, {
    packet: (packet) => {
      if (++count > 6) return
      const row = document.createElement("li")
      row.textContent = packet[0] + ":" + packet.length
      list.append(row)
    },
    ended: (why) => note("ended: " + why),
  })
}
watch().catch((error) => note("failed: " + (refusal(error) ?? error)))
</script>`

export default story(
  {
    rule: "SIM-016",
    scenario: "page-watches",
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
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      const shown = await openPagePlugin(owner, page, {
        appId: "bench-watcher",
        title: "Bench watcher",
        html: PAGE,
        rights: ["simulators.change.everywhere"],
      })
      const texts = await waitFor(
        async () => ({
          packets: await shown.locator("li").allTextContents(),
          note: await shown.locator("p").textContent(),
        }),
        ({ packets, note }) => packets.length === 6 || Boolean(note),
        abort,
        "the first packets of the picture",
      )
      assert.deepEqual(texts, {
        packets: ["5:36", "4:5", "1:4", "2:3000001", "3:5", "3:5"],
        note: "",
      })
      await owner.simulators.stop({ simulatorId: PHONE }, { requestId: randomUUID() })
      await shown.locator("p").filter({ hasText: "ended: ended" }).waitFor()
    } finally {
      phone.remove()
    }
  },
)
