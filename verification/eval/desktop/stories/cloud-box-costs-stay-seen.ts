import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const OLD_MACHINE = "vm-from-an-older-nessa"
const AFTER_A_REMOVAL_MS = 130_000
const LONG_MS = 120_000

export default story(
  {
    rule: "BOXMACHINE-010",
    scenario: "what-costs-money-stays-on-the-screen",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "clock.warp.monotonic",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      clock: { kind: "sim", reaches: "gateway" },
    },
  },
  async ({ world, people, abort }) => {
    const cloud = pretendBoxCloud()
    try {
      cloud.plant(OLD_MACHINE)
      await world.server.restart({ env: cloud.environment })
      const client = await people.owner.app()
      const windowHandle = await people.owner.window("chromium", { host: "desktop" })
      const { page } = windowHandle
      const row = page.locator("[data-cloud-box]")
      const other = page.locator(`[data-other-machine="${OLD_MACHINE}"]`)
      const soon = () => AbortSignal.any([abort, AbortSignal.timeout(LONG_MS)])
      const state = () =>
        row.evaluateAll((rows) =>
          rows[0] ? rows[0].getAttribute("data-cloud-box-state") : "none",
        )
      const reads = (wanted: string) =>
        waitFor(state, (now) => now === wanted, soon(), `the row to be ${wanted}`)

      const boxId = randomUUID()
      cloud.refuse("failed")
      await assert.rejects(
        client.machines.createBox({ boxId, name: "Studio", cloud: "boat" }),
        { code: "box_admission_refused" },
      )
      cloud.refuse(undefined)
      await openSettings(page, abort, "Devices")
      await waitFor(
        () => other.count(),
        (count) => count === 1,
        soon(),
        "the machine Nessa can't place to be listed",
      )
      await reads("failed")
      assert.deepEqual(cloud.machines(), [OLD_MACHINE])

      const choose = async (action: string) => {
        await row.locator("[data-row-more]").click()
        await page.locator(`[data-row-action="${action}"]`).click()
      }
      await choose("tryAgain")
      await waitFor(
        () => page.locator('[data-gateway-status="connected"][data-cloud-box]').count(),
        (count) => count === 1,
        soon(),
        "the box to be connected",
      )
      assert.equal(await row.count(), 1)

      cloud.trouble("away", true)
      await choose("delete")
      await page.locator('[data-row-action="confirm"]').click()
      await waitFor(
        () => client.machines.listBoxes(),
        ({ items: boxes }) => boxes[0]?.state === "removing",
        soon(),
        "the box to be on its way out",
      )
      assert.equal(cloud.machines().length, 2)
      await waitFor(
        () => row.allInnerTexts(),
        (texts) => texts.some((text) => /didn’t answer clearly/.test(text)),
        soon(),
        "the window to say that the cloud gave no answer",
      )
      cloud.trouble("away", false)
      cloud.trouble("slow-removals", true)
      await closeSettings(page, abort)

      await world.server.restart({ env: cloud.environment })
      const returned = await people.owner.app()
      await waitFor(
        () => cloud.events("remove").length,
        (removals) => removals >= 2,
        soon(),
        "the removal to be asked for again after a restart",
      )
      assert.equal((await returned.machines.listBoxes()).items[0]?.state, "removing")
      await waitFor(
        async () => {
          await world.clock.warp("monotonic", AFTER_A_REMOVAL_MS)
          return returned.machines.listBoxes()
        },
        ({ items: boxes }) => boxes.length === 0,
        soon(),
        "the box to be gone after a restart",
      )
      assert.deepEqual(cloud.machines(), [OLD_MACHINE])

      await openSettings(page, abort, "Devices")
      await waitFor(
        () => row.allInnerTexts(),
        (texts) => texts.some((text) => /no longer exists/.test(text)),
        soon(),
        "the window to say that the box is gone",
      )
      await waitFor(
        () => other.count(),
        (count) => count === 1,
        soon(),
        "the machine Nessa can't place to be listed again",
      )
      await choose("delete")
      await page.locator('[data-row-action="confirm"]').click()
      await reads("none")
    } finally {
      await cloud.close()
    }
  },
)
