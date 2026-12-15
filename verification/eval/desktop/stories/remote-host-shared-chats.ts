import assert from "node:assert/strict"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { createServer, type AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { BrowserContext, Page } from "playwright"
import { WebSocket } from "ws"
import { repoRoot, webWindowDirectory } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { openHostPage } from "../../src/host-window.ts"
import { gateway, story, systemProcesses, waitFor } from "../../src/index.ts"
import {
  fakeHosts,
  hostBundle,
  nessaHost as runHost,
} from "../host-service/fake-hosts.ts"
import { chatRow } from "../pages/rows.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HOME = ".workspace-pane-home"
const SESSION_LIST = ".workspace-list"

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

function browserPost(page: Page, path: string, body?: unknown): Promise<number> {
  return page.evaluate(
    async ({ path, body }) =>
      (
        await fetch(path, {
          method: "POST",
          headers: { "content-type": "application/json", "x-nessa-browser": "1" },
          body: body === undefined ? undefined : JSON.stringify(body),
        })
      ).status,
    { path, body },
  )
}

function sessionRows(page: Page): Promise<readonly string[]> {
  return page
    .locator(`${SESSION_LIST} [data-session-row]`)
    .evaluateAll((rows) =>
      rows
        .map((row) => row.getAttribute("data-session-row"))
        .filter((id): id is string => id !== null),
    )
}

function abortError(abort: AbortSignal): Error {
  return abort.reason instanceof Error
    ? abort.reason
    : new Error(String(abort.reason ?? "aborted"))
}

async function openSocket(options: {
  readonly url: string
  readonly headers?: Readonly<Record<string, string>>
  readonly credential: string
  readonly clientId: string
  readonly surfaceKind: "web" | "desktop"
  readonly abort: AbortSignal
}) {
  if (options.abort.aborted) {
    throw abortError(options.abort)
  }
  const socket = new WebSocket(options.url, { headers: options.headers })
  const pending = new Map<
    string,
    {
      readonly resolve: (value: Record<string, unknown>) => void
      readonly reject: (reason: Error) => void
    }
  >()
  let closedReason: Error | undefined
  let resolveOpen: (() => void) | undefined
  let rejectOpen: ((reason: Error) => void) | undefined
  const opened = new Promise<void>((resolve, reject) => {
    resolveOpen = resolve
    rejectOpen = reject
  })
  let resolveChallenge: ((nonce: string) => void) | undefined
  let rejectChallenge: ((reason: Error) => void) | undefined
  const challenge = new Promise<string>((resolve, reject) => {
    resolveChallenge = resolve
    rejectChallenge = reject
  })
  const fail = (reason: Error) => {
    if (closedReason) return
    closedReason = reason
    options.abort.removeEventListener("abort", onAbort)
    rejectOpen?.(reason)
    rejectOpen = undefined
    resolveOpen = undefined
    rejectChallenge?.(reason)
    rejectChallenge = undefined
    resolveChallenge = undefined
    for (const waiter of pending.values()) {
      waiter.reject(reason)
    }
    pending.clear()
    if (
      socket.readyState === WebSocket.CONNECTING ||
      socket.readyState === WebSocket.OPEN
    ) {
      socket.close()
    }
  }
  const onAbort = () => fail(abortError(options.abort))
  options.abort.addEventListener("abort", onAbort, { once: true })

  socket.once("open", () => {
    resolveOpen?.()
    resolveOpen = undefined
    rejectOpen = undefined
  })
  socket.on("error", (error) => {
    fail(error instanceof Error ? error : new Error(String(error)))
  })
  socket.on("close", (code, reason) => {
    fail(
      new Error(
        `${options.clientId}: socket closed (${code}${reason.length ? `: ${String(reason)}` : ""})`,
      ),
    )
  })
  socket.on("message", (raw) => {
    const frame = JSON.parse(String(raw)) as Record<string, unknown>
    if (frame.type === "event" && frame.event === "session.challenge") {
      const payload = frame.payload as { readonly nonce?: string } | undefined
      if (payload?.nonce) {
        resolveChallenge?.(payload.nonce)
        resolveChallenge = undefined
        rejectChallenge = undefined
      }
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

  await opened
  let nextId = 1
  const request = (method: string, params: Record<string, unknown>) => {
    if (closedReason) return Promise.reject(closedReason)
    if (options.abort.aborted) return Promise.reject(abortError(options.abort))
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
    close: () => fail(new Error(`${options.clientId}: closed by caller`)),
  }
}

export default story(
  {
    rule: "HOSTREM-002",
    scenario: "ssh-host-chats-shared-between-desktop-and-host-open",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const processes = systemProcesses()
    const nessa = gatewayExecutable(undefined, process.env, repoRoot, "stress")
    assert.ok(existsSync(nessa), `no nessa binary at ${nessa}`)
    const webDir = webWindowDirectory(process.env, repoRoot)
    assert.ok(
      existsSync(join(webDir, "desktop.html")),
      `no built web window at ${webDir}`,
    )

    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "desktop page exposes browser instance")
    const viewport = baseWindow.page.viewportSize()
    const userAgent = await baseWindow.page.evaluate(() => navigator.userAgent)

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
    const boxUpdatedEnv: Record<string, string> = { ...boxEnv.env, HOME: stubBin }
    writeFileSync(
      boxEnvFile,
      JSON.stringify({
        ...boxEnv,
        env: boxUpdatedEnv,
      }),
    )
    mkdirSync(join(laptop, ".ssh"), { recursive: true, mode: 0o700 })
    writeFileSync(join(laptop, ".ssh/config"), "Host box\n  User nessa\n")

    const port = await freePort()
    const laptopUrl = `http://127.0.0.1:${port}`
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
      args: [
        "server",
        "--provision-local",
        "--vault-passphrase-file",
        passphrase,
        "--web",
        webDir,
      ],
      env: laptopEnvironment,
      tag,
    })

    const contexts: BrowserContext[] = []
    const pageErrors: string[] = []
    try {
      await waitFor(
        () =>
          processes.run("curl", ["-sf", `${laptopUrl}/health`], laptopEnvironment, tag)
            .status === 0,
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
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", method: "session/update", params: { sessionId: msg.params?.sessionId ?? "eval-session-1", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "reply from box" } } } }) + "\\n")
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
      const boxWebLink = join(stubBin, ".nessa/host/current/web")
      if (!existsSync(boxWebLink)) {
        symlinkSync(webDir, boxWebLink)
      }
      const stopped = processes.run(
        join(bin, "systemctl"),
        ["--user", "stop", "nessa-host.service"],
        boxUpdatedEnv,
        tag,
      )
      assert.equal(stopped.status, 0, `box service stop failed: ${stopped.stderr}`)
      const started = processes.run(
        join(bin, "systemctl"),
        ["--user", "start", "nessa-host.service"],
        boxUpdatedEnv,
        tag,
      )
      assert.equal(started.status, 0, `box service start failed: ${started.stderr}`)
      await waitFor(
        () => {
          const checked = processes.run(
            join(stubBin, ".nessa/host/current/nessa"),
            ["service", "status", "--nonce", "readycheck1"],
            boxUpdatedEnv,
            tag,
          )
          const line = checked.stdout
            .split("\n")
            .find((text) => text.startsWith("NESSA-RECEIPT readycheck1 "))
          if (!line) return false
          const parsed = JSON.parse(line.slice("NESSA-RECEIPT readycheck1 ".length)) as {
            readonly listening?: { readonly tcp?: unknown } | null
          }
          const tcp = parsed.listening?.tcp
          if (typeof tcp !== "string") return false
          return (
            processes.run("curl", ["-sf", `http://${tcp}/health`], boxUpdatedEnv, tag)
              .status === 0
          )
        },
        (up) => up,
        abort,
        "restarted box service to answer /health",
      )

      const rows = (call("remote.list").items ?? []) as readonly RemoteRow[]
      assert.equal(rows.length, 1)
      const boxGatewayId = rows[0].gatewayId
      const laptopPanelToken = readFileSync(
        join(laptop, "data/auth/surfaces/nessa-panel.token"),
        "utf8",
      ).trim()
      const laptopSession = await openSocket({
        url: `ws://127.0.0.1:${port}/session`,
        credential: laptopPanelToken,
        clientId: "nessa-desktop",
        surfaceKind: "desktop",
        abort,
      })
      let desktopCredential: unknown
      try {
        desktopCredential = (
          await laptopSession.request("remote.credential", { id: rows[0].id })
        ).credential
      } finally {
        laptopSession.close()
      }
      assert.equal(typeof desktopCredential, "string", "remote.credential returns secret")

      const opener = processes.spawn({
        command: nessa,
        args: ["host", "open", "box", "--json"],
        env: laptopEnvironment,
        tag,
      })
      try {
        await waitFor(
          () => {
            if (existsSync(opened)) return true
            const exited = opener.exitStatus()
            if (exited !== undefined) {
              throw new Error(`nessa host open exited early with status ${exited}`)
            }
            return false
          },
          (ready) => ready,
          abort,
          "host open to write sign-in link",
        )
        const link = readFileSync(opened, "utf8").trim()
        const openUrl = new URL(link)
        const boxPort = Number(openUrl.port)

        await waitFor(
          () =>
            processes.run(
              "curl",
              ["-sf", `${openUrl.origin}/health`],
              laptopEnvironment,
              tag,
            ).status === 0,
          (up) => up,
          abort,
          "box gateway to answer /health through host open forward",
        )

        const boxSession = await openSocket({
          url: `ws://${openUrl.host}/session`,
          credential: desktopCredential as string,
          clientId: "nessa-desktop-remote",
          surfaceKind: "desktop",
          abort,
        })
        try {
          assert.equal(
            boxSession.principalId,
            "surface:nessa-panel",
            "desktop remote signs in as the host owner principal",
          )

          await waitFor(
            async () => {
              const agents = (await boxSession.request("agents.list", {}))
                .runtimes as readonly Record<string, unknown>[]
              const claude = agents.find((runtime) => runtime.agent === "claude")
              return claude?.state === "ready" && claude?.provisional === false
            },
            (ready) => ready,
            abort,
            "claude runtime to become ready on SSH host",
          )

          const browserContext = await browser.newContext({
            viewport: viewport ?? undefined,
            userAgent,
          })
          contexts.push(browserContext)
          const browserPage = await browserContext.newPage()
          browserPage.on("pageerror", (error) =>
            pageErrors.push(`host-open pageerror: ${error.message}`),
          )
          await browserPage.goto(link, {
            waitUntil: "domcontentloaded",
            timeout: 60_000,
          })
          await waitFor(
            () => browserPost(browserPage, "/browser/check"),
            (status) => status === 204,
            abort,
            "host open browser login code to establish session",
          )
          await waitFor(
            () => browserPage.locator(".desktop-composer").count(),
            (count) => count > 0,
            abort,
            "host open browser window to render composer",
          )

          const browserPrompt = "hello from host open"
          await browserPage.keyboard.press("ControlOrMeta+KeyN")
          const browserHome = browserPage.locator(`${FOCUSED_PANE} ${PANE_HOME}`)
          await waitFor(
            () => browserHome.locator("textarea").count(),
            (count) => count > 0,
            abort,
            "new session composer in host open browser",
          )
          await browserHome.locator("textarea").fill(browserPrompt)
          await browserHome.getByRole("button", { name: "Send" }).click()

          const browserChatId = await waitFor(
            async () => {
              const listed = (await boxSession.request("conversation.list", {}))
                .conversations as readonly {
                readonly conversationId: string
                readonly title?: string | null
                readonly preview?: string | null
              }[]
              return (
                listed.find(
                  (each) =>
                    (each.title ?? "").includes(browserPrompt) ||
                    (each.preview ?? "").includes(browserPrompt),
                )?.conversationId ?? null
              )
            },
            (id) => id !== null,
            abort,
            "host open message to create a conversation on box",
          )
          assert.ok(browserChatId, "host open started a conversation")

          const desktopContext = await browser.newContext({
            viewport: viewport ?? undefined,
            userAgent,
            bypassCSP: true,
          })
          contexts.push(desktopContext)
          const desktopPage = await desktopContext.newPage()
          desktopPage.on("pageerror", (error) =>
            pageErrors.push(`desktop pageerror: ${error.message}`),
          )
          await desktopPage.exposeFunction(
            "__NESSA_SSH_HOST",
            (command: string, args: Record<string, unknown>) => {
              if (command === "ssh_forwards_hold") {
                const hosts = Array.isArray(args?.hosts)
                  ? (args.hosts as Array<{ gatewayId?: string }>)
                  : []
                return hosts.some((each) => each.gatewayId === boxGatewayId)
                  ? [
                      {
                        forward: "fwd-box",
                        seq: 1,
                        gatewayId: boxGatewayId,
                        sshAlias: "box",
                        port: boxPort,
                        phase: "connected",
                        generation: 1,
                        fails: 0,
                        detail: "",
                      },
                    ]
                  : []
              }
              if (command === "ssh_host_run") {
                return {
                  ok: true,
                  operation: String(args?.action ?? ""),
                  host: "",
                  hosts: [{ alias: "box" }],
                }
              }
              return null
            },
          )
          await openHostPage(desktopPage, {
            url: laptopUrl,
            credential: laptopPanelToken,
          })

          const boxSection = desktopPage.locator("section.workspace-section").filter({
            has: desktopPage
              .locator('[data-row="section"]')
              .getByText("box", { exact: true }),
          })
          await waitFor(
            async () =>
              (await boxSection.count()) > 0 &&
              (await boxSection.locator(".workspace-section-status").count()) === 0 &&
              (await boxSection.getByText("Conversations", { exact: true }).count()) > 0,
            (ready) => ready,
            abort,
            "desktop sidebar to show connected box host with Conversations",
          )
          await boxSection.getByText("Conversations", { exact: true }).first().click()

          const qualifiedBrowserChat = `gw:${boxGatewayId}:${browserChatId}`
          await waitFor(
            () => chatRow(desktopPage, qualifiedBrowserChat).count(),
            (count) => count > 0,
            abort,
            "desktop host Conversations to list chat started in host open",
          )

          const desktopPrompt = "hello from desktop app"
          await desktopPage.keyboard.press("ControlOrMeta+KeyN")
          const desktopHome = desktopPage.locator(`${FOCUSED_PANE} ${PANE_HOME}`)
          await waitFor(
            () => desktopHome.locator("textarea").count(),
            (count) => count > 0,
            abort,
            "new session composer in desktop host Conversations",
          )
          await desktopHome.locator("textarea").fill(desktopPrompt)
          await desktopHome.getByRole("button", { name: "Send" }).click()

          const desktopChatId = await waitFor(
            async () => {
              const listed = (await boxSession.request("conversation.list", {}))
                .conversations as readonly {
                readonly conversationId: string
                readonly title?: string | null
                readonly preview?: string | null
              }[]
              return (
                listed.find(
                  (each) =>
                    each.conversationId !== browserChatId &&
                    ((each.title ?? "").includes(desktopPrompt) ||
                      (each.preview ?? "").includes(desktopPrompt)),
                )?.conversationId ?? null
              )
            },
            (id) => id !== null,
            abort,
            "desktop message to create a conversation on box",
          )
          assert.ok(desktopChatId, "desktop app started a conversation on box")

          await waitFor(
            () => sessionRows(browserPage),
            (ids) => ids.includes(desktopChatId),
            abort,
            "host open browser to list chat started in desktop app",
          )

          const listedCredentials = (await boxSession.request("credential.list", {}))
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
          assert.deepEqual(pageErrors, [], "browser and desktop windows logged no errors")
        } finally {
          boxSession.close()
        }
      } finally {
        processes.signal(opener.pid, "SIGINT")
        await opener.exited
      }
    } finally {
      for (const context of contexts) {
        await context.close()
      }
      if (laptopGateway.exitStatus() === undefined) {
        processes.signalGroup(laptopGateway.pid, "SIGTERM")
        await laptopGateway.exited
      }
      fakes.stop()
      rmSync(scratch, { recursive: true, force: true })
      rmSync(stubBin, { recursive: true, force: true })
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
