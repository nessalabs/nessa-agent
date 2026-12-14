import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { createServer, type AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { WebSocket } from "ws"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { gateway, story, systemProcesses, waitFor } from "../../src/index.ts"
import {
  fakeHosts,
  hostBundle,
  nessaHost as runHost,
} from "../host-service/fake-hosts.ts"

type RemoteRow = {
  readonly id: string
  readonly sshAlias: string
  readonly gatewayId: string
}

function freePort(): Promise<number> {
  return new Promise((done) => {
    const server = createServer()
    server.listen(0, "127.0.0.1", () => {
      const address = server.address() as AddressInfo
      server.close(() => done(address.port))
    })
  })
}

async function openSocket(options: {
  readonly url: string
  readonly headers?: Readonly<Record<string, string>>
  readonly credential: string
  readonly clientId: string
  readonly surfaceKind: "web" | "desktop"
}) {
  const socket = new WebSocket(options.url, { headers: options.headers })
  const pending = new Map<
    string,
    {
      readonly resolve: (value: Record<string, unknown>) => void
      readonly reject: (reason: Error) => void
    }
  >()
  let resolveChallenge: ((nonce: string) => void) | undefined
  const challenge = new Promise<string>((resolve) => {
    resolveChallenge = resolve
  })
  socket.on("message", (raw) => {
    const frame = JSON.parse(String(raw)) as Record<string, unknown>
    if (frame.type === "event" && frame.event === "session.challenge") {
      const payload = frame.payload as { readonly nonce?: string } | undefined
      if (payload?.nonce) resolveChallenge?.(payload.nonce)
      return
    }
    if (frame.type === "res" && typeof frame.id === "string") {
      const waiter = pending.get(frame.id)
      if (!waiter) return
      pending.delete(frame.id)
      if (frame.ok === true) {
        waiter.resolve((frame.payload as Record<string, unknown>) ?? {})
      } else {
        const error = frame.error as { readonly code?: string } | undefined
        waiter.reject(
          new Error(
            `${options.clientId}: gateway refused ${frame.id}: ${error?.code ?? "unknown"}`,
          ),
        )
      }
    }
  })
  await new Promise<void>((resolve, reject) => {
    socket.once("open", () => resolve())
    socket.once("error", reject)
  })
  let nextId = 1
  const request = (method: string, params: Record<string, unknown>) => {
    const id = `r-${nextId++}`
    return new Promise<Record<string, unknown>>((resolve, reject) => {
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ type: "req", id, method, params }))
    })
  }
  const nonce = await challenge
  const ready = await request("session.authenticate", {
    minVersion: 1,
    maxVersion: 1,
    nonce,
    credential: options.credential,
    client: { id: options.clientId },
    surface: { kind: options.surfaceKind, instance: `eval-${options.clientId}` },
  })
  return {
    principalId: String(ready.principalId ?? ""),
    request,
    close: () => socket.close(),
  }
}

export default story(
  {
    rule: "HOSTREM-002",
    scenario: "ssh-host-chats-shared-between-desktop-and-host-open",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const processes = systemProcesses()
    const nessa = gatewayExecutable(undefined, process.env, repoRoot, "stress")
    assert.ok(existsSync(nessa), `no nessa binary at ${nessa}`)

    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-remote-shared-"))
    const stubBinParent = join(repoRoot, "target/eval")
    mkdirSync(stubBinParent, { recursive: true, mode: 0o700 })
    const stubBin = mkdtempSync(join(stubBinParent, "stub-claude-"))
    const laptop = join(scratch, "laptop")
    mkdirSync(laptop, { recursive: true, mode: 0o700 })
    const fakes = fakeHosts(scratch, { box: null })
    const { bin } = fakes
    const opened = join(scratch, "opened.txt")
    writeFileSync(
      join(bin, "browser"),
      `#!/bin/sh\nsed -n 's/.*url=\\([^"]*\\)".*/\\1/p' "$1" > ${opened}.part && mv ${opened}.part ${opened}\n`,
      { mode: 0o755 },
    )
    const boxEnvFile = join(fakes.laptop.NESSA_FAKE_SSH_HOSTS, "box", "environment.json")
    const boxEnv = JSON.parse(readFileSync(boxEnvFile, "utf8")) as {
      readonly env: Record<string, string>
    }
    const boxLocalBin = join(stubBin, ".local/bin")
    mkdirSync(boxLocalBin, { recursive: true, mode: 0o700 })
    writeFileSync(
      join(boxLocalBin, "claude"),
      '#!/bin/sh\necho "2.1.257 (Claude Code)"\n',
      { mode: 0o755 },
    )
    writeFileSync(
      boxEnvFile,
      JSON.stringify({
        ...boxEnv,
        env: { ...boxEnv.env, HOME: stubBin },
      }),
    )
    mkdirSync(join(laptop, ".ssh"), { recursive: true, mode: 0o700 })
    writeFileSync(join(laptop, ".ssh/config"), "Host box\n  User nessa\n")

    const port = await freePort()
    const passphrase = join(scratch, "passphrase")
    writeFileSync(passphrase, "remote-host-shared-chats-passphrase\n", { mode: 0o600 })
    const laptopEnvironment: Record<string, string> = {
      PATH: `${bin}:${process.env.PATH ?? ""}`,
      HOME: laptop,
      NESSA_STAGE: "prod",
      NESSA_HOST: "127.0.0.1",
      NESSA_PORT: String(port),
      NESSA_DATA_DIR: join(laptop, "data"),
      ...fakes.laptop,
      NESSA_BROWSER_PROGRAM: join(bin, "browser"),
    }
    const tag = `eval-remote-shared-${world.id}`
    const bundlePath = hostBundle(scratch, nessa, "0.0.1")
    const nessaHost = (...args: readonly string[]) =>
      runHost(nessa, laptopEnvironment, ...args)

    function call(
      method: string,
      params: Readonly<Record<string, unknown>> = {},
    ): Record<string, unknown> {
      const result = processes.run(
        nessa,
        ["call", method, "--params", JSON.stringify(params)],
        laptopEnvironment,
        tag,
      )
      return JSON.parse(result.stdout) as Record<string, unknown>
    }

    const laptopGateway = processes.spawn({
      command: nessa,
      args: ["server", "--provision-local", "--vault-passphrase-file", passphrase],
      env: laptopEnvironment,
      tag,
    })

    try {
      await waitFor(
        () =>
          processes.run(
            "curl",
            ["-sf", `http://127.0.0.1:${port}/health`],
            laptopEnvironment,
            tag,
          ).status === 0,
        (up) => up,
        abort,
        "laptop gateway to answer /health",
      )

      const added = nessaHost("add", "box", "--bundle", bundlePath)
      assert.equal(added.receipt?.ok, true, "initial host add succeeds")
      const readded = nessaHost("add", "box", "--bundle", bundlePath)
      assert.equal(readded.receipt?.ok, true, "re-adding the same host succeeds")

      const claudeHarness = JSON.parse(
        readFileSync(
          join(repoRoot, "crates/nessa-sdk/harnesses/claude-acp/package.json"),
          "utf8",
        ),
      ) as {
        readonly dependencies: Readonly<Record<string, string>>
      }
      const claudeAdapterVersion =
        claudeHarness.dependencies["@agentclientprotocol/claude-agent-acp"]
      assert.ok(claudeAdapterVersion, "claude-acp harness declares adapter version")

      const acpStub = join(stubBin, "acp-stub.mjs")
      writeFileSync(
        acpStub,
        `import { createInterface } from "node:readline"
const rl = createInterface({ input: process.stdin })
let n = 0
let model = "claude-sonnet-5"
let mode = "default"
const configOptions = () => [
  { id: "model", currentValue: model },
  { id: "mode", currentValue: mode },
]
rl.on("line", (line) => {
  if (!line.trim()) return
  const msg = JSON.parse(line)
  if (msg.id === undefined) return
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: 1, agentInfo: { name: "claude-agent-acp", version: ${JSON.stringify(claudeAdapterVersion)} }, agentCapabilities: {} } }) + "\\n")
  } else if (msg.method === "session/new") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { sessionId: "eval-session-" + (++n), configOptions: configOptions() } }) + "\\n")
  } else if (msg.method === "session/set_config_option") {
    if (msg.params?.configId === "model" && typeof msg.params?.value === "string") model = msg.params.value
    if (msg.params?.configId === "mode" && typeof msg.params?.value === "string") mode = msg.params.value
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { configOptions: configOptions() } }) + "\\n")
  } else if (msg.method === "session/prompt") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { stopReason: "end_turn" } }) + "\\n")
  } else {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: {} }) + "\\n")
  }
})
`,
        { mode: 0o600 },
      )
      writeFileSync(
        join(stubBin, ".nessa/host/current/node"),
        `#!/bin/sh\nexec "${process.execPath}" "${acpStub}"\n`,
        { mode: 0o755 },
      )

      const rows = (call("remote.list").items ?? []) as readonly RemoteRow[]
      assert.equal(rows.length, 1)
      const laptopPanelToken = readFileSync(
        join(laptop, "data/auth/surfaces/nessa-panel.token"),
        "utf8",
      ).trim()
      const laptopSession = await openSocket({
        url: `ws://127.0.0.1:${port}/session`,
        credential: laptopPanelToken,
        clientId: "nessa-desktop",
        surfaceKind: "desktop",
      })
      const desktopCredential = (
        await laptopSession.request("remote.credential", { id: rows[0].id })
      ).credential
      laptopSession.close()
      assert.equal(typeof desktopCredential, "string", "remote.credential returns secret")

      const opener = processes.spawn({
        command: nessa,
        args: ["host", "open", "box", "--json"],
        env: laptopEnvironment,
        tag,
      })
      try {
        await waitFor(
          () => existsSync(opened),
          (ready) => ready,
          abort,
          "host open to write sign-in link",
        )
        const link = readFileSync(opened, "utf8").trim()
        const openUrl = new URL(link)
        const openOrigin = openUrl.origin
        const loginCode = openUrl.hash.replace(/^#login=/, "")

        const claimResponse = await fetch(`${openOrigin}/browser/claim`, {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "x-nessa-browser": "1",
            origin: openOrigin,
          },
          body: JSON.stringify({ code: loginCode }),
        })
        assert.equal(claimResponse.status, 204, "host open login code claims cleanly")
        const sessionCookie = (claimResponse.headers.get("set-cookie") ?? "").split(
          ";",
        )[0]

        const browserSession = await openSocket({
          url: `ws://${openUrl.host}/browser/session`,
          headers: { origin: openOrigin, cookie: sessionCookie },
          credential: "",
          clientId: "nessa-browser",
          surfaceKind: "web",
        })
        const desktopSession = await openSocket({
          url: `ws://${openUrl.host}/session`,
          credential: desktopCredential as string,
          clientId: "nessa-desktop-remote",
          surfaceKind: "desktop",
        })
        try {
          assert.equal(browserSession.principalId, "surface:nessa-panel")
          assert.equal(
            desktopSession.principalId,
            "surface:nessa-panel",
            "desktop remote and host open browser share one owner principal",
          )

          let claudeRuntime: Record<string, unknown> | undefined
          for (let attempt = 0; attempt < 20; attempt += 1) {
            const agents = (await browserSession.request("agents.list", {}))
              .runtimes as readonly Record<string, unknown>[]
            claudeRuntime = agents.find((runtime) => runtime.agent === "claude")
            if (
              claudeRuntime?.state === "ready" &&
              claudeRuntime?.provisional === false
            ) {
              break
            }
            await new Promise((resolve) => setTimeout(resolve, 250))
          }
          assert.equal(
            claudeRuntime?.state,
            "ready",
            `claude runtime ready on SSH host: ${JSON.stringify(claudeRuntime)}`,
          )

          const browserChat = randomUUID()
          await browserSession.request("conversation.create", {
            conversationId: browserChat,
            requestId: randomUUID(),
            agent: "claude",
          })
          await browserSession.request("conversation.send", {
            conversationId: browserChat,
            requestId: randomUUID(),
            executionId: randomUUID(),
            text: "hello from host open",
            attachments: [],
            files: [],
          })
          await waitFor(
            async () => {
              const desktopListed = (
                await desktopSession.request("conversation.list", {})
              ).conversations as readonly { readonly conversationId: string }[]
              return desktopListed.some((chat) => chat.conversationId === browserChat)
            },
            (listed) => listed,
            abort,
            "desktop host Conversations to list chat started in host open",
          )

          const desktopChat = randomUUID()
          await desktopSession.request("conversation.create", {
            conversationId: desktopChat,
            requestId: randomUUID(),
            agent: "claude",
          })
          await desktopSession.request("conversation.send", {
            conversationId: desktopChat,
            requestId: randomUUID(),
            executionId: randomUUID(),
            text: "hello from desktop app",
            attachments: [],
            files: [],
          })
          await waitFor(
            async () => {
              const browserListed = (
                await browserSession.request("conversation.list", {})
              ).conversations as readonly { readonly conversationId: string }[]
              return browserListed.some((chat) => chat.conversationId === desktopChat)
            },
            (listed) => listed,
            abort,
            "host open browser to list chat started in desktop app",
          )

          const listedCredentials = (await desktopSession.request("credential.list", {}))
            .credentials as readonly {
            readonly id: string
            readonly principalId: string
            readonly revokedAt: number | null
          }[]
          assert.equal(
            listedCredentials.some((entry) =>
              entry.principalId.startsWith("host-client:"),
            ),
            false,
            "re-adding the host leaves no separate host-client principal",
          )
          const liveHostCredentials = listedCredentials.filter(
            (entry) => entry.id.startsWith("host-client:") && entry.revokedAt === null,
          )
          assert.equal(
            liveHostCredentials.length,
            1,
            "re-adding the host leaves exactly one live host-client credential",
          )
          assert.equal(liveHostCredentials[0]?.principalId, "surface:nessa-panel")
        } finally {
          browserSession.close()
          desktopSession.close()
        }
      } finally {
        processes.signal(opener.pid, "SIGINT")
        await opener.exited
      }
    } finally {
      if (laptopGateway.exitStatus() === undefined) {
        processes.signalGroup(laptopGateway.pid, "SIGTERM")
        await laptopGateway.exited
      }
      fakes.stop()
      rmSync(scratch, { recursive: true, force: true })
      rmSync(stubBin, { recursive: true, force: true })
    }
  },
)
