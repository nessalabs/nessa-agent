import { spawnSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import {
  STRESS,
  stressScenario,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { viewUntil } from "../lib/replica-pair.mjs"
import {
  SANDBOX_AGENT,
  alive,
  leaderFront,
  quote,
  recordedRunners,
  runnerWrapper,
} from "../lib/sandbox-gateway.mjs"

const WAKE_MS = 5_000
const LOST_RUNNER_MS = 5_000
const SETTLES_WITHIN_MS = 180_000
const ONE_RUNNER_MS = 30_000

export default {
  name: "sandboxRunners",
  needs: [],
  async start(context) {
    if (context.harness !== "pair")
      throw new CannotRun("the sandboxRunners fixture serves a replica pair")
    if (context.agent !== SANDBOX_AGENT)
      throw new CannotRun(`sandbox chats run ${SANDBOX_AGENT}, not ${context.agent}`)
    const scratch = mkdtempSync(join(tmpdir(), "nessa-sandbox-runners-"))
    context.defer(() => rmSync(scratch, { recursive: true, force: true }))
    const scenario = join(scratch, "stress.json")
    writeFileSync(scenario, JSON.stringify(stressScenario({ agent: SANDBOX_AGENT })))
    const drop = join(scratch, "drop-next-start")
    const { wrapper, standIn } = runnerWrapper(
      scratch,
      "sandboxRunners",
      scenario,
      `if [ "$1" != archive ] && [ -e ${quote(drop)} ]; then rm -f ${quote(drop)}; exit 0; fi`,
    )
    let pair = null
    let chat = null
    const front = await leaderFront(() => pair?.replicas ?? [])
    context.defer(() => front.close())
    const runners = () => (pair ? recordedRunners(pair.directory).filter(alive) : [])
    context.defer(() => {
      if (!pair) return
      const left = spawnSync("pgrep", ["-f", "--", `--root ${pair.directory}/`], {
        encoding: "utf8",
      })
      for (const pid of left.stdout.split("\n").map(Number).filter(Boolean)) {
        try {
          process.kill(pid, "SIGKILL")
        } catch (error) {
          if (error.code !== "ESRCH") throw error
        }
      }
    })
    const leading = async (of, ms) => {
      pair = of
      return of.connect(await of.leader(ms))
    }
    return {
      environment: {
        NESSA_SANDBOX_PROVIDER: "local-process",
        NESSA_SANDBOX_RUNNER: wrapper,
        NESSA_SANDBOX_MCP_STAND_IN: standIn,
        NESSA_SANDBOX_RUNNER_URL: front.url,
        NESSA_SANDBOX_WAKE_MS: String(WAKE_MS),
        NESSA_SANDBOX_LOST_RUNNER_MS: String(LOST_RUNNER_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
      runners,
      dropNextStart: () => writeFileSync(drop, ""),
      startWaitsToDrop: () => existsSync(drop),
      async reset(of) {
        const client = await leading(of, 60_000)
        try {
          const { lease } = await client.conversation.read(chat)
          return await client.wire.request("conversation.resetSandbox", {
            conversationId: chat,
            requestId: randomUUID(),
            expectedLease: lease?.revision ?? 0,
          })
        } finally {
          client.close()
        }
      },
      async settle(of, label) {
        const end = Date.now() + SETTLES_WITHIN_MS
        let last = "no leader"
        let tries = 0
        while (Date.now() < end) {
          tries += 1
          let client = null
          try {
            client = await leading(of, Math.max(1_000, end - Date.now()))
            if (!chat) {
              const id = randomUUID()
              await client.conversation.create({
                conversationId: id,
                agent: SANDBOX_AGENT,
              })
              chat = id
            }
            const text = `${STRESS.reply} chaos ${label} ${tries} ${randomUUID()}`
            await client.conversation.submit(client.conversation.prepare(chat, text))
            const mine = (view) =>
              view.messages?.find(
                (each) =>
                  each.userText === text &&
                  each.status !== "running" &&
                  each.status !== "queued",
              )
            const view = await viewUntil(
              client,
              chat,
              mine,
              Math.max(1_000, end - Date.now()),
            )
            const message = mine(view)
            if (message?.status !== "completed" || view.sandbox?.state !== "awake") {
              last = `the turn is ${message?.status ?? view.unreadable ?? JSON.stringify(view.messages?.map((each) => each.status))} with the sandbox ${JSON.stringify(view.sandbox)}`
            } else {
              const until = Date.now() + ONE_RUNNER_MS
              while (runners().length !== 1 && Date.now() < until) await sleep(250)
              const live = runners()
              if (live.length === 1)
                return {
                  chat,
                  generation: view.sandbox.generation,
                  runner: live[0],
                  tries,
                }
              last = `${live.length} runners run beside a completed turn: ${live.join(", ")}`
            }
          } catch (error) {
            last = String(error?.message ?? error)
          } finally {
            client?.close()
          }
          await sleep(500)
        }
        throw new Error(`the sandbox chat did not settle ${label}: ${last}`)
      },
    }
  },
}
