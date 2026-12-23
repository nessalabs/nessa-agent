import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettingsTab } from "../../src/window-settings.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const OLD_MACHINE = "vm-from-an-older-nessa"
const AFTER_A_REMOVAL_MS = 130_000
const LONG_MS = 25_000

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
      const state = async () =>
        (await row.count()) > 0 ? row.getAttribute("data-cloud-box-state") : "none"
      const reads = (wanted: string) =>
        waitFor(state, (now) => now === wanted, soon(), `the row to be ${wanted}`)

      const boxId = randomUUID()
      cloud.refuse("failed")
      await assert.rejects(
        client.cloud.boxes.create({ boxId, name: "Studio", cloud: "boat" }),
        { refusal: "cloud_box_admission_refused" },
      )
      cloud.refuse(undefined)
      await openSettingsTab(page, abort, "Connections", "Gateways")
      await waitFor(
        () => other.count(),
        (count) => count === 1,
        soon(),
        "the machine Nessa can't place to be listed",
      )
      await reads("failed")
      assert.deepEqual(cloud.machines(), [OLD_MACHINE])

      await row.locator('[data-cloud-box-action="tryAgain"]').click()
      await waitFor(
        () => page.locator('[data-gateway-status="connected"][data-cloud-box]').count(),
        (count) => count === 1,
        soon(),
        "the box to be connected",
      ).catch(async (error) => {
        console.error("DBGR", await page.locator("body").innerText(), JSON.stringify(await client.cloud.boxes.list()))
        throw error
      })
      assert.equal(await row.count(), 1)

      cloud.trouble("away", true)
      const box = page.locator(`[data-cloud-box="${boxId}"]`)
      await box.getByRole("button", { name: "Delete VM" }).click()
      await waitFor(
        () => client.cloud.boxes.list(),
        ({ boxes }) => boxes[0]?.state === "removing",
        soon(),
        "the box to be on its way out",
      )
      assert.equal(cloud.machines().length, 2)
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
      assert.equal((await returned.cloud.boxes.list()).boxes[0]?.state, "removing")
      await world.clock.warp("monotonic", AFTER_A_REMOVAL_MS)
      await waitFor(
        () => returned.cloud.boxes.list(),
        ({ boxes }) => boxes.length === 0,
        soon(),
        "the box to be gone after a restart",
      )
      assert.deepEqual(cloud.machines(), [OLD_MACHINE])

      await openSettingsTab(page, abort, "Connections", "Gateways")
      await reads("none")
      assert.equal(await other.count(), 1)
    } catch (error) {
      const { execSync } = await import("node:child_process")
      const root = cloud.environment.NESSA_CLOUD_BOX_HOST
      const sh = (c: string) => { try { return execSync(c, { encoding: "utf8" }) } catch (e) { return String(e) } }
      console.error("DBG", cloud.events().slice(-15), sh(`ls -laR ${root}/vms | grep -v "^total\|^$" | head -70; tail -n 60 ${root}/vms/*/.nessa-box/*.log ${root}/vms/*/*.log || true`).slice(0, 9000))
      console.error("DBGL", people.owner && sh("pgrep -af nessa-eval-box-cloud").slice(0, 2000))
      throw error
    } finally {
      cloud.close()
    }
  },
)
