import assert from "node:assert/strict"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { request as plainRequest } from "node:http"
import { createServer as createHttpsServer } from "node:https"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { connect as tlsConnect } from "node:tls"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createClaudeTeamChat, withSandboxEgress } from "../sandbox-egress.ts"
import {
  parseSandboxEgressConnections,
  type SandboxEgressConnection,
} from "../sandbox-gateway.ts"
import { createTlsAuthority } from "../tls-ca.ts"
import { sendText } from "../../src/client-steps.ts"

const ALLOWED_HOST = "registry.npmjs.org"
const UNLISTED_HOST = "outside.example"
const OUTSIDE_ADDRESS = "203.0.113.10"
const CA_INSIDE = "/run/nessa-eval-egress/ca.pem"
const TURN_UIDS = [20_000, 20_999] as const
const ENDED_STATES = new Set([
  "completed",
  "failed",
  "cancelled",
  "aborted",
  "interrupted",
  "stopped",
])

const shellQuote = (word: string) => `'${word.replaceAll("'", "'\\''")}'`

function claimsOf(token: string): { readonly turn?: string } | null {
  const [, body] = token.split(".")
  try {
    return JSON.parse(Buffer.from(body ?? "", "base64url").toString("utf8")) as {
      readonly turn?: string
    }
  } catch {
    return null
  }
}

function parseKeyValues(text: string): Readonly<Record<string, string>> {
  const result: Record<string, string> = {}
  for (const line of text.split("\n")) {
    const eq = line.indexOf("=")
    if (eq > 0) result[line.slice(0, eq)] = line.slice(eq + 1)
  }
  return result
}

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
    needs: ["world.sandbox.root", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.sandbox(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, seed, abort }) => {
    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-egress-"))
    const logPath = join(scratch, "gateway.log")
    const seenHosts: string[] = []

    const authority = createTlsAuthority(scratch, {
      name: ALLOWED_HOST,
      alt: `DNS:${ALLOWED_HOST},DNS:${UNLISTED_HOST}`,
    })
    const hostsPath = join(scratch, "hosts")
    writeFileSync(
      hostsPath,
      `127.0.0.1 localhost\n${OUTSIDE_ADDRESS} ${ALLOWED_HOST} ${UNLISTED_HOST}\n`,
      {
        mode: 0o644,
      },
    )
    const caPath = join(scratch, "ca.pem")
    writeFileSync(caPath, authority.ca, { mode: 0o644 })

    const fakeUpstream = createHttpsServer(
      { key: authority.key, cert: authority.cert },
      (req, res) => {
        const host = String(req.headers.host ?? "").split(":")[0] ?? ""
        seenHosts.push(host)
        res.writeHead(200, { "content-type": "text/plain" }).end("ok")
      },
    )
    await new Promise<void>((resolve, reject) => {
      fakeUpstream.once("error", reject)
      fakeUpstream.listen(0, "127.0.0.1", () => resolve())
    })
    const upstreamPort = (fakeUpstream.address() as AddressInfo).port

    try {
      await withSandboxEgress(
        world,
        {
          abort,
          forwards: [{ address: OUTSIDE_ADDRESS, port: 443, to: upstreamPort }],
          steps: [
            "mkdir -p /run/nessa-eval-egress",
            "mount -t tmpfs -o mode=755 tmpfs /run/nessa-eval-egress",
            `cp ${shellQuote(caPath)} ${CA_INSIDE}`,
            `mount --bind ${shellQuote(hostsPath)} /etc/hosts`,
          ],
          env: { NESSA_EVAL_LOG: logPath },
        },
        async ({ provider: probe, egress, workloadPort, model }) => {
          let client: Awaited<ReturnType<typeof people.owner.app>> | undefined
          try {
            client = await people.owner.app()
            const claude = world.agent("claude")
            const waitSettled = async (conversationId: string, userText: string) => {
              const found = await waitFor(
                async () => {
                  const view = await client!.sessions.get({ sessionId: conversationId })
                  const turn = view.messages.find((each) => each.userText === userText)
                  return turn && ENDED_STATES.has(turn.status) ? turn : null
                },
                (turn) => turn !== null,
                AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
                `turn ${JSON.stringify(userText)} to settle`,
              )
              assert.ok(found)
              assert.equal(found.status, "completed")
              return found
            }

            const teamChat = await createClaudeTeamChat(client, {
              provider: probe,
              name: `eval-egress-${seed}`,
              model,
            })
            const sendPrompt = (text: string) => sendText(client!, teamChat, text)

            const allowedScript = [
              `code=$(curl -sS -m 20 --cacert ${CA_INSIDE} -o /dev/null -w "%{http_code}" https://${ALLOWED_HOST}/ 2>/dev/null || echo 0)`,
              'echo "allowed=$code"',
              'echo "proxy=$HTTPS_PROXY"',
              `curl -sS -m 5 --cacert ${CA_INSIDE} -o /dev/null --noproxy "*" https://${ALLOWED_HOST}/ 2>/dev/null; echo "directExit=$?"`,
              'echo "uid=$(id -u)"',
            ].join("\n")
            await claude.queueTurn({
              steps: [
                { do: "run", script: allowedScript, save: "out" },
                { do: "text", chunks: ["${out.stdout}"] },
                { do: "end" },
              ],
            })
            const allowedPrompt = `egress allowed ${seed}`
            await sendPrompt(allowedPrompt)
            const allowedTurn = await waitSettled(teamChat, allowedPrompt)
            const allowedText = allowedTurn.parts
              .filter((part) => part.kind === "text")
              .map((part) => (part as { text?: string }).text ?? "")
              .join("")
            const allowedKv = parseKeyValues(allowedText)
            const uid = Number(allowedKv.uid)
            assert.ok(
              uid >= TURN_UIDS[0] && uid <= TURN_UIDS[1],
              `turn ran as isolated uid ${allowedKv.uid}`,
            )
            assert.equal(
              allowedKv.allowed,
              "200",
              `allowed host answered ${allowedKv.allowed}`,
            )
            assert.equal(
              seenHosts.includes(ALLOWED_HOST),
              true,
              "allowed host received request through runner proxy",
            )
            assert.ok(
              allowedKv.proxy?.startsWith("http://127.0.0.1:"),
              `HTTPS_PROXY is runner proxy: ${allowedKv.proxy}`,
            )
            assert.notEqual(
              allowedKv.directExit,
              "0",
              "direct request bypassing proxy was refused",
            )

            const outsideScript = [
              `curl -sS -m 20 --cacert ${CA_INSIDE} -o /dev/null -w "connect=%{http_connect}\\n" https://${UNLISTED_HOST}/ 2>/dev/null`,
              'echo "exit=$?"',
              `curl -sS -m 5 --cacert ${CA_INSIDE} -o /dev/null --noproxy "*" https://${UNLISTED_HOST}/ 2>/dev/null`,
              'echo "directExit=$?"',
            ].join("\n")
            await claude.queueTurn({
              steps: [
                { do: "run", script: outsideScript, save: "out" },
                { do: "text", chunks: ["${out.stdout}"] },
                { do: "end" },
              ],
            })
            const outsidePrompt = `egress outside ${seed}`
            await sendPrompt(outsidePrompt)
            const outsideTurn = await waitSettled(teamChat, outsidePrompt)
            const outsideText = outsideTurn.parts
              .filter((part) => part.kind === "text")
              .map((part) => (part as { text?: string }).text ?? "")
              .join("")
            const outsideKv = parseKeyValues(outsideText)
            assert.equal(outsideKv.connect, "403")
            assert.notEqual(outsideKv.exit, "0")
            assert.notEqual(outsideKv.directExit, "0")
            assert.equal(
              seenHosts.includes(UNLISTED_HOST),
              false,
              "unlisted host never received a request",
            )

            const readEgressLog = (): readonly SandboxEgressConnection[] =>
              existsSync(logPath)
                ? parseSandboxEgressConnections(readFileSync(logPath, "utf8"))
                : []
            await waitFor(
              () => {
                const connections = readEgressLog()
                return (
                  connections.some(
                    (each) =>
                      each.host === ALLOWED_HOST && each.port === 443 && each.allowed,
                  ) &&
                  connections.some(
                    (each) =>
                      each.host === UNLISTED_HOST && each.port === 443 && !each.allowed,
                  )
                )
              },
              (recorded) => recorded,
              AbortSignal.any([abort, AbortSignal.timeout(20_000)]),
              "gateway to log both allowed and refused egress connections",
            )

            const beforeCalls = probe.seen().length
            await claude.queueTurn({
              steps: [
                { do: "model", keepErrors: true, save: "call" },
                { do: "credential", save: "token" },
                {
                  do: "text",
                  chunks: [
                    "status=${call.status}\nprovider=${call.responseId}\ntoken=${token}\n",
                  ],
                },
                { do: "end" },
              ],
            })
            const tokenPrompt = `egress model token ${seed}`
            await sendPrompt(tokenPrompt)
            const tokenTurn = await waitSettled(teamChat, tokenPrompt)
            const tokenText = tokenTurn.parts
              .filter((part) => part.kind === "text")
              .map((part) => (part as { text?: string }).text ?? "")
              .join("")
            const tokenKv = parseKeyValues(tokenText)
            const realToken = tokenKv.token ?? ""
            assert.ok(
              realToken.startsWith("nt1."),
              `real turn token minted: ${JSON.stringify(realToken)}`,
            )
            assert.equal(claimsOf(realToken)?.turn, tokenTurn.turnId)
            assert.equal(tokenKv.status, "200")
            assert.ok(
              probe
                .seen()
                .slice(beforeCalls)
                .some((each) => each.providerRequestId === tokenKv.provider),
              "model call reached fake provider through egress",
            )

            const seenBeforeReplay = probe.seen().length
            const bare = await withoutCertificate(workloadPort, realToken)
            assert.equal(
              bare.refused,
              true,
              `workload listener refused real token without client cert: ${bare.answer}`,
            )
            const localStatus = await asLocalWorkload(egress.url, realToken)
            assert.equal(
              localStatus,
              401,
              "local egress listener refused sandbox turn token",
            )
            assert.equal(
              probe.seen().length,
              seenBeforeReplay,
              "replayed turn token without sandbox cert never reached provider",
            )
          } finally {
            client?.close()
          }
        },
      )
    } finally {
      await new Promise<void>((resolve) => {
        fakeUpstream.closeAllConnections()
        fakeUpstream.close(() => resolve())
      })
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
