import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { startOutside, SERVICES, type Service } from "../../outside/world.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openVault } from "../compute.ts"
import { seedConversation } from "../../turns/turns.ts"

const SHAPES = { boat: "small", modal: "cpu", lambda: "gpu_1x_a100" } as const
const KEYS = [
  { cloud: "modal", keyId: "ak-local", key: "as-local" },
  { cloud: "lambda", key: "local-lambda-key" },
] as const

async function freePorts(count: number): Promise<readonly number[]> {
  const servers = Array.from({ length: count }, () => createServer())
  const listening = servers.map(
    (server) => new Promise<void>((done) => server.listen(0, "127.0.0.1", done)),
  )
  await Promise.all(listening)
  const ports = servers.map((server) => (server.address() as AddressInfo).port)
  await Promise.all(servers.map((server) => new Promise((done) => server.close(done))))
  return ports
}

const codeOf = (error: unknown) => (error as { readonly code?: string }).code

export default story(
  {
    rule: "STANDIN-008",
    scenario: "gateway-uses-the-outside-world",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const { directory } = world.server
    const [control, ...ports] = await freePorts(SERVICES.length + 1)
    const each = <T>(value: (port: number) => T) =>
      Object.fromEntries(SERVICES.map((id, at) => [id, value(ports[at])])) as Record<
        Service,
        T
      >
    const settings = join(directory, "outside-settings.json")
    const allow = (most: number | null) =>
      writeFileSync(
        settings,
        JSON.stringify({ machines: { most, startSeconds: 0, stopSeconds: 0 } }),
      )
    allow(3)
    const outside = await startOutside(
      {
        folder: join(directory, "outside"),
        settings,
        gatewayData: join(directory, "outside"),
        realAgents: true,
        website: "http://127.0.0.1:1",
        control,
        ports: each((port) => port),
        addresses: each((port) => `http://127.0.0.1:${port}`),
      },
      () => world.clock.wallNow(),
    )
    try {
      await world.server.restart({ env: { ...outside.environment.gateway } })
      const owner = await people.owner.client()
      await openVault(owner)
      const { machines, issues, voice } = owner

      for (const account of KEYS) {
        const wrong = { ...account, key: "another-key" }
        assert.equal(
          await machines.connectComputeAccount(wrong).catch(codeOf),
          "compute_key_refused",
        )
        await machines.connectComputeAccount(account)
      }
      await machines.signInBoat()
      const signIn = await waitFor(
        async () => (await machines.getBoatStatus()).signIn?.url,
        (url) => typeof url === "string",
        abort,
        "the page of the Boat sign-in",
      )
      await fetch(signIn ?? "")
      await waitFor(
        () => machines.getBoatStatus(),
        ({ state }) => state === "connected",
        abort,
        "Boat to be connected",
      )

      for (const [cloud, shape] of Object.entries(SHAPES) as [
        keyof typeof SHAPES,
        string,
      ][]) {
        const ask = { cloud, group: "lab", size: 1, shape, seconds: 3600 }
        const { machines: made } = await machines.startComputeGroup(ask)
        assert.equal(made.length, 1, cloud)
        const ran = await waitFor(
          () =>
            machines
              .runComputeGroupScript({
                cloud,
                group: "lab",
                machine: 0,
                script: "echo from $(basename $PWD); exit 3",
                seconds: 30,
              })
              .catch(() => undefined),
          (answer) => answer !== undefined,
          abort,
          `a command on ${cloud}`,
        )
        const said = Buffer.from(ran?.stdout ?? "", "base64").toString()
        assert.deepEqual([ran?.code, said], [3, `from ${made[0]?.id}\n`], cloud)
      }
      const more = { group: "more", size: 1, seconds: 3600 }
      const full = {
        boat: "compute_quota",
        modal: "compute_quota",
        lambda: "compute_no_room",
      }
      for (const cloud of ["boat", "modal", "lambda"] as const)
        assert.equal(
          await machines
            .startComputeGroup({ ...more, cloud, shape: SHAPES[cloud] })
            .catch(codeOf),
          full[cloud],
        )
      for (const cloud of ["boat", "modal", "lambda"] as const)
        assert.equal(
          (await machines.stopComputeGroup({ cloud, group: "lab" })).stopped,
          1,
          cloud,
        )

      await issues.connectGithub()
      const approving = await waitFor(
        () => issues.getGithubStatus(),
        ({ state }) => state === "connecting",
        abort,
        "GitHub to ask for approval",
      )
      assert.equal(approving.state, "connecting")
      const github = `http://127.0.0.1:${ports[SERVICES.indexOf("github")]}`
      await fetch(`${github}/login/device`, { method: "POST" })
      await waitFor(
        () => issues.getGithubStatus(),
        ({ state }) => state === "connected",
        abort,
        "GitHub to be connected",
      )

      const { conversationId } = await seedConversation(
        await people.owner.app(),
        (turn) => world.agent("codex").queueTurn(turn),
        "codex",
        "a chat somebody talks to",
        abort,
      )
      await voice.setKey({ key: "another-key" })
      assert.equal(
        await voice.startCall({ sessionId: conversationId }).catch(codeOf),
        "voice_key_rejected",
      )
      await voice.setKey({ key: "sk-local" })
      const { callUrl, clientSecret } = await voice.startCall({
        sessionId: conversationId,
      })
      const call = new WebSocket(`${callUrl}?secret=${clientSecret}`)
      const asked = new Promise<string>((done, fail) => {
        call.addEventListener("message", ({ data }) => {
          if (String(data).includes("function_call")) done(String(data))
        })
        call.addEventListener("error", () => fail(new Error("the call did not open")))
      })
      await waitFor(
        async () => outside.says("Fix the export button"),
        (calls) => calls === 1,
        abort,
        "the call to be open",
      )
      assert.match(await asked, /send_to_agent/)
      call.close()
    } finally {
      await outside.close()
    }
  },
)
