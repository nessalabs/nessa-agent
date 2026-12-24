import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openVault } from "../compute.ts"
import { connectBoat, outsideFor } from "../outside.ts"

const BOX_MS = 120_000
const NO_WAIT = { most: null, startSeconds: 0, stopSeconds: 0 }

const codeOf = (error: unknown) => (error as { readonly code?: string }).code

export default story(
  {
    rule: "STANDIN-009",
    scenario: "agents-live-on-pretend-machines",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const outside = await outsideFor(world.server.directory, () => world.clock.wallNow())
    try {
      await world.server.restart({ env: { ...outside.environment.gateway } })
      const owner = await people.owner.client()
      await openVault(owner)
      const { machines } = owner
      const soon = () => AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)])
      const box = { boxId: randomUUID(), name: "Studio", cloud: "boat" } as const
      const boxIs = (wanted: string) =>
        waitFor(
          () => machines.listBoxes(),
          ({ boxes }) => boxes[0]?.state === wanted,
          soon(),
          `the box to be ${wanted}`,
        )
      const machineIs = (wanted: string | undefined) =>
        waitFor(
          () => outside.machines(),
          (listed) => listed[0]?.state === wanted,
          soon(),
          `the machine to be ${wanted}`,
        )

      assert.equal(await machines.createBox(box).catch(codeOf), "cloud_not_configured")
      assert.deepEqual(await outside.machines(), [])
      await connectBoat(owner, abort)

      await outside.settings({ machines: { ...NO_WAIT, most: 0 } })
      const full = await machines.createBox(box).catch(codeOf)
      assert.equal(full, "cloud_box_no_funds")
      assert.deepEqual(await outside.machines(), [])

      await outside.settings({ machines: { ...NO_WAIT, startSeconds: 2 } })
      const asked = world.clock.wallNow()
      await machines.createBox(box)
      await boxIs("running")
      assert.ok(world.clock.wallNow() - asked >= 2000)
      const [{ id }] = await outside.machines()
      await machineIs("ready")

      await outside.stopMachine(id)
      await machineIs("stopped")
      await machines.wakeBox({ boxId: box.boxId })
      await machineIs("ready")
      await boxIs("running")

      await machines.deleteBox({ boxId: box.boxId })
      await machineIs(undefined)
    } finally {
      await outside.close()
    }
  },
)
