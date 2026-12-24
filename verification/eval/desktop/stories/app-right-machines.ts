import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { sendText } from "../../src/client-steps.ts"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { LAMBDA_KEY as KEY, listenAsLambda, openVault } from "../compute.ts"
import { refusal } from "../conversations.ts"
import { COMPUTE_AUDIT, type AuditRecord } from "../records/audit.ts"

const LIST = {
  checkedOn: "2026-12-01",
  prices: [
    {
      cloud: "lambda",
      shape: "gpu_1x_a10",
      gpu: "A10",
      gpus: 1,
      microsPerHour: 1_290_000,
    },
  ],
}

async function listenAsPriceList() {
  const server = createServer((_request, response) =>
    response.end(JSON.stringify({ from: "https://example.com", ...LIST })),
  )
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  const { port } = server.address() as AddressInfo
  return { url: `http://127.0.0.1:${port}/prices.json`, close: () => server.close() }
}

export default story(
  {
    rule: "APPRIGHT-019",
    scenario: "plugin-rents-and-its-agent-works-there",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const lambda = await listenAsLambda()
    const prices = await listenAsPriceList()
    try {
      await world.server.restart({
        env: {
          NESSA_COMPUTE_LAMBDA_API: lambda.url,
          NESSA_COMPUTE_PRICES_URL: prices.url,
        },
      })
      const owner = await people.owner.app()
      await openVault(owner)
      const cloud = "lambda" as const
      await owner.machines.connectComputeAccount({ cloud, key: KEY })
      const { app: none } = await installedApp(world, owner, "none", ["sessions.change"])
      const { app: reader } = await installedApp(world, owner, "reader", [
        "compute.read.everywhere",
      ])
      const { app: renter, principal } = await installedApp(world, owner, "renter", [
        "sessions.change",
        "compute.change.everywhere",
      ])
      try {
        assert.equal(await refusal(none.machines.listComputePrices()), "not_allowed")
        const read = await reader.machines.listComputePrices()
        assert.equal(read.checkedOn, LIST.checkedOn, "the list is read, not built in")
        assert.equal(read.items[0]?.microsPerHour, 1_290_000)
        const ask = { cloud, group: "far", size: 1, shape: "gpu_1x_a10", seconds: 3600 }
        assert.equal(await refusal(reader.machines.startComputeGroup(ask)), "not_allowed")
        for (const closed of [
          renter.machines.connectComputeAccount({ cloud, key: KEY }),
          renter.machines.disconnectComputeAccount({ cloud }),
        ])
          assert.equal(await refusal(closed), "not_allowed")

        await waitFor(
          () => lambda.running(),
          (running) => running === 0,
          abort,
          "a machine whose time was up before to be ended",
        )
        await renter.machines.startComputeGroup(ask)
        assert.equal(lambda.running(), 1)

        const asked = async (app: typeof renter, appId: string) => {
          const project = (await owner.plugins.list()).items.find(
            (each) => each.pluginId === appId,
          )?.setup?.projectId
          assert.ok(project, `${appId} has its own project`)
          const conversationId = randomUUID()
          await app.sessions.create({
            sessionId: conversationId,
            projectId: project,
            agent: AGENT,
            approvalMode: "auto",
          })
          await world.agent(AGENT).queueTurn({
            steps: [
              {
                do: "tool",
                title: "See the machine",
                call: {
                  server: "nessa-machines",
                  tool: "machine_status",
                  arguments: { cloud, group: "far" },
                },
                save: "seen",
              },
              { do: "text", chunks: ["Ready: ${seen.ready}"] },
              { do: "end" },
            ],
          })
          await sendText(app, conversationId, "Look at the machine.")
          const view = await waitFor(
            () => app.sessions.get({ sessionId: conversationId }),
            ({ messages }) => messages.some((each) => each.status === "completed"),
            abort,
            "the agent to look at the machine",
          )
          return view.messages
            .flatMap((each) => [
              each.error ?? "",
              ...(each.parts ?? []).map((part) => part.text ?? ""),
            ])
            .join("")
        }
        assert.match(await asked(renter, "renter"), /Ready: true/)
        assert.match(await asked(none, "none"), /machines_not_allowed/)

        assert.equal(
          (await renter.machines.stopComputeGroup({ cloud, group: "far" })).stopped,
          1,
        )
        const records = await world.records.read<AuditRecord>(COMPUTE_AUDIT)
        assert.ok(
          records.some(
            ({ value }) =>
              value.action === "start_asked" && JSON.stringify(value).includes(principal),
          ),
          "the record names the plugin that rented",
        )
      } finally {
        none.close()
        reader.close()
        renter.close()
      }
    } finally {
      lambda.close()
      prices.close()
    }
  },
)
