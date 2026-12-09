import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { request as plainRequest } from "node:http"
import { createServer as createHttpsServer } from "node:https"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { basename, dirname, join } from "node:path"
import { connect as tlsConnect } from "node:tls"
import { evalRoot, repoRoot } from "../../src/capabilities.ts"
import { freePort } from "../../src/gateway-env.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  sandboxRunnerExecutable,
  startForwardBridge,
  type ForwardBridge,
} from "../../src/sandbox.ts"
import { startEgressProcess } from "../egress-process.ts"
import { withModelProvider } from "../fake-model-probe.ts"
import {
  parseSandboxEgressConnections,
  type SandboxEgressConnection,
} from "../sandbox-gateway.ts"
import { createTlsAuthority } from "../tls-ca.ts"

const ALLOWED_HOST = "registry.npmjs.org"
const UNLISTED_HOST = "outside.example"
const CA_INSIDE = "/run/nessa-eval-egress/ca.pem"
const TURN_UIDS = [20_000, 20_999] as const
const UI_TIMEOUT_MS = 15_000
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

function readClaudeArgv(namespace: string): {
  readonly argv: readonly string[]
  readonly model: string
} {
  const raw = JSON.parse(readFileSync(join(namespace, "config.json"), "utf8")) as {
    agents?: {
      runtimes?: Record<
        string,
        { command?: string; stagedRuntime?: string[]; args?: string[]; model?: string }
      >
    }
  }
  const runtime = raw.agents?.runtimes?.claude
  assert.ok(runtime?.command && runtime.model, "claude runtime configured")
  return {
    argv: [runtime.command, ...(runtime.stagedRuntime ?? []), ...(runtime.args ?? [])],
    model: runtime.model,
  }
}

function controlDirOf(argv: readonly string[]): string | undefined {
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index]!
    if (arg === "--control" && index + 1 < argv.length) return argv[index + 1]
    if (arg.startsWith("--control=")) return arg.slice("--control=".length)
  }
  return undefined
}

function writeIsolatedEgressWrapper(options: {
  readonly scratch: string
  readonly runner: string
  readonly agentArgv: readonly string[]
  readonly caPath: string
  readonly hostsPath: string
  readonly forwards: readonly { readonly port: number; readonly socket: string }[]
}): string {
  const { scratch, runner, agentArgv, caPath, hostsPath, forwards } = options
  chmodSync(scratch, 0o755)
  const agent = join(scratch, "claude-agent-acp")
  writeFileSync(agent, `#!/bin/sh\nexec ${agentArgv.map(shellQuote).join(" ")}\n`, {
    mode: 0o755,
  })
  chmodSync(agent, 0o755)
  const controlDir = controlDirOf(agentArgv)
  const inside = join(evalRoot, "src/sandbox-netns-inside.ts")
  const forwardSpec = forwards.map(({ port, socket }) => `${port}@${socket}`).join(",")
  const readyPrefix = join(scratch, "netns-ready")
  const insideScript = [
    "ip link set lo up",
    `ready=${shellQuote(readyPrefix)}.$$`,
    'rm -f "$ready"',
    `${shellQuote(process.execPath)} ${shellQuote(inside)} ${shellQuote(forwardSpec)} "$ready" &`,
    "tries=0",
    'while [ ! -e "$ready" ] && [ "$tries" -lt 200 ]; do sleep 0.05; tries=$((tries + 1)); done',
    'rm -f "$ready"',
    'exec "$@"',
  ].join("\n")
  const wrapper = join(scratch, "runner")
  writeFileSync(
    wrapper,
    [
      "#!/bin/sh",
      "set -eu",
      'if [ -z "${NESSA_EVAL_EGRESS_ENTERED:-}" ]; then',
      '  NESSA_EVAL_EGRESS_ENTERED=1 exec unshare -m --propagation private "$0" "$@"',
      "fi",
      "unset NESSA_EVAL_EGRESS_ENTERED",
      'root=""',
      'previous=""',
      'for word in "$@"; do',
      '  if [ "$previous" = "--root" ]; then root="$word"; fi',
      '  previous="$word"',
      "done",
      'if [ -n "$root" ]; then',
      '  mkdir -p "$root/opt/nessa/agents/claude"',
      `  cp ${shellQuote(agent)} "$root/opt/nessa/agents/claude/claude-agent-acp"`,
      "fi",
      ...(controlDir ? [`chmod -R a+rwX ${shellQuote(controlDir)}`] : []),
      "mkdir -p /run/nessa-eval-egress",
      "mount -t tmpfs -o mode=755 tmpfs /run/nessa-eval-egress",
      `cp ${shellQuote(caPath)} ${CA_INSIDE}`,
      `mount --bind ${shellQuote(hostsPath)} /etc/hosts`,
      `exec unshare -n sh -c ${shellQuote(insideScript)} sh ${shellQuote(runner)} "$@"`,
      "",
    ].join("\n"),
    { mode: 0o755 },
  )
  chmodSync(wrapper, 0o755)
  return wrapper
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
    const gatewayEndpoint = world.gateway
    assert.ok(gatewayEndpoint, "world.gateway is available")
    const gatewayPort = Number(new URL(gatewayEndpoint.url).port)
    const instanceName = basename(gatewayEndpoint.namespace)
    const runner = sandboxRunnerExecutable(undefined, process.env, repoRoot)
    assert.equal(existsSync(runner), true, `runner built at ${runner}`)
    const standIn =
      process.env.NESSA_SANDBOX_MCP_STAND_IN ??
      join(dirname(runner), "nessa-mcp-stand-in")

    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-egress-"))
    const logPath = join(scratch, "gateway.log")
    const seenHosts: string[] = []
    const bridges: ForwardBridge[] = []

    const authority = createTlsAuthority(scratch, {
      name: ALLOWED_HOST,
      alt: `DNS:${ALLOWED_HOST},DNS:${UNLISTED_HOST}`,
    })
    const hostsPath = join(scratch, "hosts")
    writeFileSync(hostsPath, `127.0.0.1 localhost ${ALLOWED_HOST} ${UNLISTED_HOST}\n`, {
      mode: 0o644,
    })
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
    const workloadPort = await freePort()
    const egressPort = await freePort()

    try {
      const gatewayBridge = await startForwardBridge(
        gatewayPort,
        join(scratch, `forward-${gatewayPort}.sock`),
      )
      bridges.push(gatewayBridge)
      const workloadBridge = await startForwardBridge(
        workloadPort,
        join(scratch, `forward-${workloadPort}.sock`),
      )
      bridges.push(workloadBridge)
      const upstreamBridge = await startForwardBridge(
        upstreamPort,
        join(scratch, `forward-${upstreamPort}.sock`),
      )
      bridges.push(upstreamBridge)

      const claudeLaunch = readClaudeArgv(gatewayEndpoint.namespace)
      const wrapper = writeIsolatedEgressWrapper({
        scratch,
        runner,
        agentArgv: claudeLaunch.argv,
        caPath,
        hostsPath,
        forwards: [
          { port: gatewayPort, socket: gatewayBridge.socket },
          { port: workloadPort, socket: workloadBridge.socket },
          { port: 443, socket: upstreamBridge.socket },
        ],
      })

      await withModelProvider(world, async (probe) => {
        await world.server.restart({
          env: {
            NESSA_SANDBOX_PROVIDER: "local-process",
            NESSA_SANDBOX_RUNNER: wrapper,
            NESSA_SANDBOX_MCP_STAND_IN: standIn,
            NESSA_EVAL_LOG: logPath,
            NESSA_EGRESS_ANTHROPIC_URL: probe.anthropicUrl,
            NESSA_EGRESS_OPENAI_URL: probe.openaiUrl,
            NESSA_EGRESS_REPORT_ACCOUNTS: probe.reportAccountsPath,
            NESSA_MODEL_EGRESS_URL: `https://127.0.0.1:${workloadPort}`,
          },
        })

        const egress = await startEgressProcess({
          environment: {
            NESSA_STAGE: "ci",
            NESSA_DATA_DIR: world.server.directory,
            NESSA_INSTANCE: instanceName,
          },
          port: egressPort,
          workloadPort,
          providerUrl: probe.url,
          abort,
        })
        let client: Awaited<ReturnType<typeof people.owner.client>> | undefined
        let window: Awaited<ReturnType<typeof people.owner.window>> | undefined
        try {
          client = await people.owner.client()
          window = await people.owner.window("chromium")
          const claude = world.agent("claude")
          const focusedPane = () =>
            window!.page.locator("[data-pane-key][data-pane-focused]")

          const sendNewChat = async (text: string) => {
            const beforeIds = new Set(
              (await client!.conversation.list()).conversations.map(
                (each) => each.conversationId,
              ),
            )
            await window!.page.keyboard.press("ControlOrMeta+KeyN")
            const field = focusedPane().locator("textarea").first()
            await waitFor(
              async () => (await field.count()) > 0 && (await field.isVisible()),
              (ready) => ready,
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "composer textarea to appear",
            )
            await field.fill(text)
            const sendButton = focusedPane().getByRole("button", {
              name: "Send",
              exact: true,
            })
            await waitFor(
              async () =>
                (await sendButton.count()) > 0 && (await sendButton.isEnabled()),
              (ready) => ready,
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "Send button to enable",
            )
            await sendButton.click({ timeout: UI_TIMEOUT_MS })
            const created = await waitFor(
              async () =>
                (await client!.conversation.list()).conversations.find(
                  (each) => !beforeIds.has(each.conversationId),
                )?.conversationId ?? null,
              (id) => id !== null,
              AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
              "new conversation id",
            )
            assert.ok(created)
            return created
          }

          const sendFollowUp = async (text: string) => {
            const field = focusedPane().locator("textarea").first()
            await field.fill(text)
            await focusedPane()
              .getByRole("button", { name: "Send", exact: true })
              .click({ timeout: UI_TIMEOUT_MS })
            await waitFor(
              async () => (await field.count()) > 0 && (await field.inputValue()) === "",
              (cleared) => cleared,
              AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
              "composer to clear",
            )
          }

          const waitSettled = async (conversationId: string, userText: string) => {
            const found = await waitFor(
              async () => {
                const view = await client!.conversation.read(conversationId)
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
              { do: "text", chunks: ["${out}"] },
              { do: "end" },
            ],
          })
          const allowedPrompt = `egress allowed ${seed}`
          const conversationId = await sendNewChat(allowedPrompt)
          const allowedTurn = await waitSettled(conversationId, allowedPrompt)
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
              { do: "text", chunks: ["${out}"] },
              { do: "end" },
            ],
          })
          const outsidePrompt = `egress outside ${seed}`
          await sendFollowUp(outsidePrompt)
          const outsideTurn = await waitSettled(conversationId, outsidePrompt)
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

          const base = `eval-egress-${seed}`
          const listed = await client.groups.list()
          const root = listed.groups.find((each) => each.parentId === null)
          assert.ok(root, "root group exists")
          const team = await client.groups.create(
            listed.revision,
            root.id,
            `${base} team`,
          )
          const session = await client.auth.session()
          assert.ok(session.membershipId)
          await client.groups.addMember(
            (await client.groups.list()).revision,
            team.groupId,
            session.membershipId,
          )
          const profiles = await client.team.profiles(team.groupId)
          const savedProfile = await client.team.saveProfile(profiles.revision, {
            ownerId: team.groupId,
            name: `${base} profile`,
            agent: "claude",
            model: claudeLaunch.model,
          })
          const account = await client.modelAccounts.get(team.groupId)
          await client.modelAccounts.setKey(
            base,
            account.revision,
            team.groupId,
            "anthropic",
            probe.key(base),
          )
          const teamChannel = await client.channels.create({
            requestId: `${base}-team-channel`,
            name: `${base} project`,
            agent: "claude",
            model: claudeLaunch.model,
            coordinator: false,
          })
          await client.channels.transfer({
            requestId: `${base}-team-transfer`,
            channelId: teamChannel.channelId,
            to: { kind: "group", id: team.groupId },
            profileId: savedProfile.profileId,
          })
          const teamChat = randomUUID()
          await client.conversation.create({
            conversationId: teamChat,
            agent: "claude",
            channelId: teamChannel.channelId,
          })

          const teamRow = window.page.locator(`[data-session-row="${teamChat}"]`).first()
          await waitFor(
            async () => (await teamRow.count()) > 0 && (await teamRow.isVisible()),
            (visible) => visible,
            AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
            "team chat row to appear in sidebar",
          )
          await teamRow.click({ timeout: UI_TIMEOUT_MS })

          const beforeCalls = probe.seen().length
          await claude.queueTurn({
            steps: [
              { do: "model", model: "claude-fake-1", keepErrors: true, save: "call" },
              { do: "credential", save: "token" },
              {
                do: "text",
                chunks: [
                  "status=${call.status}\nprovider=${call.providerRequestId}\ntoken=${token}\n",
                ],
              },
              { do: "end" },
            ],
          })
          const tokenPrompt = `egress model token ${seed}`
          await sendFollowUp(tokenPrompt)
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
          assert.equal(claimsOf(realToken)?.turn, tokenTurn.executionId)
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
          const errors = window ? [...window.errors()] : []
          await window?.close().catch(() => {})
          client?.close()
          await egress.stop()
          assert.deepEqual(errors, [], `unexpected window errors: ${errors.join("; ")}`)
        }
      })
    } finally {
      await Promise.allSettled(bridges.map((bridge) => bridge.close()))
      await new Promise<void>((resolve) => {
        fakeUpstream.closeAllConnections()
        fakeUpstream.close(() => resolve())
      })
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
