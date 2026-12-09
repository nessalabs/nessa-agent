import assert from "node:assert/strict"
import { request as plainRequest } from "node:http"
import { connect as tlsConnect } from "node:tls"
import { freePort } from "../../src/gateway-env.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startEgressProcess } from "../egress-process.ts"
import { withModelProvider } from "../fake-model-probe.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

function withoutCertificate(
  port: number,
  token: string,
): Promise<{ readonly refused: boolean; readonly answer: string }> {
  return new Promise((resolve) => {
    const socket = tlsConnect({
      host: "127.0.0.1",
      port,
      servername: "egress.local.nessa.internal",
      rejectUnauthorized: false,
    })
    let answer = ""
    const body = JSON.stringify({ model: "claude-fake-1", max_tokens: 16, messages: [] })
    socket.on("secureConnect", () =>
      socket.write(
        `POST /anthropic/v1/messages HTTP/1.1\r\nhost: egress\r\nx-api-key: ${token}\r\ncontent-type: application/json\r\nanthropic-version: 2023-06-01\r\ncontent-length: ${body.length}\r\nconnection: close\r\n\r\n${body}`,
      ),
    )
    socket.on("data", (chunk) => {
      answer += chunk.toString("utf8")
    })
    socket.setTimeout(15_000, () => socket.destroy())
    socket.on("error", () => resolve({ refused: true, answer }))
    socket.on("close", () => resolve({ refused: !answer.startsWith("HTTP/"), answer }))
  })
}

function asLocalWorkload(url: string, token: string): Promise<number | undefined> {
  return new Promise((resolve, reject) => {
    const body = JSON.stringify({ model: "claude-fake-1", max_tokens: 16, messages: [] })
    const asked = plainRequest(
      `${url}/anthropic/v1/messages`,
      {
        method: "POST",
        headers: {
          "x-api-key": token,
          "content-type": "application/json",
          "anthropic-version": "2023-06-01",
        },
      },
      (response) => {
        response.resume()
        response.on("end", () => resolve(response.statusCode))
      },
    )
    asked.on("error", reject)
    asked.end(body)
  })
}

export default story(
  {
    rule: "SBXACC-002",
    scenario: "isolated-sandbox-egress-and-tokens",
    needs: [
      "world.sandbox.root",
      "world.window.chromium",
      "people.window",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.sandbox(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, seed, abort }) => {
    const workloadPort = await freePort()
    const egressPort = await freePort()
    await withModelProvider(world, async (probe) => {
      const stack = await prepareSandboxGateway({
        world,
        owner: people.owner,
        abort,
        environment: {
          NESSA_EGRESS_ANTHROPIC_URL: probe.anthropicUrl,
          NESSA_EGRESS_OPENAI_URL: probe.openaiUrl,
          NESSA_EGRESS_REPORT_ACCOUNTS: probe.reportAccountsPath,
          NESSA_MODEL_EGRESS_URL: `https://127.0.0.1:${workloadPort}`,
        },
      })
      try {
        const egress = await startEgressProcess({
          environment: {
            NESSA_STAGE: "ci",
            NESSA_DATA_DIR: world.server.directory,
          },
          port: egressPort,
          workloadPort,
          providerUrl: probe.url,
          abort,
        })
        try {
          const claude = world.agent("claude")
          const promptText = `sandbox egress check ${seed}`
          const replyText = `sandbox-egress-reply-${seed}`
          await claude.queueTurn({
            steps: [{ do: "text", chunks: [replyText] }, { do: "end" }],
          })
          const conversationId = await stack.startChat(promptText, abort)
          const settled = await stack.waitTurnSettled(conversationId, promptText, abort)
          assert.equal(settled.status, "completed")
          await stack.waitTranscriptContains(replyText, abort)

          const awake = await stack.waitSandbox(
            conversationId,
            (sandbox) => sandbox?.state === "awake",
            abort,
          )
          assert.equal(awake?.state, "awake")

          const fakeToken = `nt1.fake-unauthenticated-${seed}`
          const seenBefore = probe.seen().length
          const bare = await withoutCertificate(workloadPort, fakeToken)
          assert.equal(
            bare.refused,
            true,
            `workload listener must refuse connection without client cert: ${bare.answer}`,
          )
          const localStatus = await asLocalWorkload(egress.url, fakeToken)
          assert.equal(
            localStatus,
            401,
            "local egress listener refuses invalid turn token",
          )
          await waitFor(
            () => probe.seen().length === seenBefore,
            (unchanged) => unchanged,
            AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
            "unauthenticated token never reached model provider",
          )
        } finally {
          await egress.stop()
        }
      } finally {
        await stack.close()
      }
    })
  },
)
