import assert from "node:assert/strict"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { createConnection, createServer, type AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { gateway, story, systemProcesses, waitFor } from "../../src/index.ts"
import {
  fakeHosts,
  hostBundle,
  nessaHost as runHost,
} from "../host-service/fake-hosts.ts"

type RemoteRow = {
  readonly sshAlias: string
  readonly gatewayId: string
  readonly buildVersion: string
  readonly localPort: number
}

type ForwardView = {
  readonly phase?: string
  readonly port?: number
  readonly generation?: number
  readonly removed?: boolean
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

function portHeld(port: number): Promise<boolean> {
  return new Promise((done) => {
    const probe = createServer()
    probe.once("error", () => done(true))
    probe.listen(port, "127.0.0.1", () => probe.close(() => done(false)))
  })
}

export default story(
  {
    rule: "HOSTREM-001",
    scenario: "remote-host-add-update-forward-open-and-remove",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const processes = systemProcesses()
    const nessa = gatewayExecutable(undefined, process.env, repoRoot, "stress")
    assert.ok(existsSync(nessa), `no nessa binary at ${nessa}`)

    const holderCandidate =
      process.env.NESSA_SSH_FORWARD_HOLD ?? join(dirname(nessa), "examples/hold")
    const holder = existsSync(holderCandidate)
      ? holderCandidate
      : join(repoRoot, "target/debug/examples/hold")

    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-remote-host-"))
    const laptop = join(scratch, "laptop")
    mkdirSync(laptop, { recursive: true, mode: 0o700 })
    const fakes = fakeHosts(scratch, {
      box: null,
      walled: "forwarding",
      stranger: "auth",
    })
    const { bin } = fakes
    const boxHome = fakes.homes.box
    const opened = join(scratch, "opened.txt")
    writeFileSync(
      join(bin, "browser"),
      `#!/bin/sh\nsed -n 's/.*url=\\([^"]*\\)".*/\\1/p' "$1" > ${opened}.part && mv ${opened}.part ${opened}\n`,
      { mode: 0o755 },
    )
    mkdirSync(join(laptop, ".ssh"), { recursive: true, mode: 0o700 })
    writeFileSync(
      join(laptop, ".ssh/config"),
      "Host box walled\n  User nessa\nHost *.corp\n",
    )

    const port = await freePort()
    const passphrase = join(scratch, "passphrase")
    writeFileSync(passphrase, "remote-host-verification-passphrase\n", { mode: 0o600 })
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
    const tag = `eval-remote-host-${world.id}`

    const bundle = (version: string, options?: { broken?: boolean }) =>
      hostBundle(scratch, nessa, version, options)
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
      try {
        return JSON.parse(result.stdout) as Record<string, unknown>
      } catch {
        return { stdout: result.stdout, stderr: result.stderr }
      }
    }

    function healthCode(targetPort: number): string {
      return processes.run(
        "curl",
        [
          "-s",
          "-m",
          "20",
          "-o",
          "/dev/null",
          "-w",
          "%{http_code}",
          `http://127.0.0.1:${targetPort}/health`,
        ],
        laptopEnvironment,
        tag,
      ).stdout
    }

    async function heldForward(row: RemoteRow): Promise<void> {
      const sockets = mkdtempSync(join(tmpdir(), "nf-"))
      const views: ForwardView[] = []
      const child = processes.spawn({
        command: holder,
        args: [
          "--ssh",
          fakes.laptop.NESSA_SSH_PROGRAM,
          "--alias",
          "box",
          "--gateway-id",
          row.gatewayId,
          "--port",
          String(row.localPort),
          "--dir",
          sockets,
        ],
        env: laptopEnvironment,
        tag,
        holdStdin: true,
        onStdoutLine: (text) => {
          if (text.startsWith("{")) views.push(JSON.parse(text) as ForwardView)
        },
      })
      const master = `/ssh( .*)? -M( .*)? -S ${sockets}/`
      const killMaster = () =>
        processes.run("pkill", ["-f", master], laptopEnvironment, tag)
      const masters = () =>
        processes
          .run("pgrep", ["-f", master], laptopEnvironment, tag)
          .stdout.split("\n")
          .filter((line) => line.length > 0)

      try {
        const up = await waitFor(
          () => views.find((view) => view.phase === "up"),
          (view) => view !== undefined,
          abort,
          "held forward to come up",
        )
        assert.ok(up)
        assert.equal(up.port, row.localPort)
        assert.equal(healthCode(row.localPort), "200")

        const controlName = readdirSync(sockets).find((name) => name.startsWith("c"))
        assert.ok(controlName, "running master has a control socket")
        const control = join(sockets, controlName)
        await new Promise<void>((done, reject) => {
          const client = createConnection(control)
          client.once("error", reject)
          client.once("connect", () => client.end())
          client.once("close", () => done())
        })
        const probe = processes.run(
          fakes.laptop.NESSA_SSH_PROGRAM,
          ["-S", control, "-O", "check", "--", "box"],
          laptopEnvironment,
          tag,
        )
        assert.equal(probe.status, 0, "cancelled control client leaves master up")

        killMaster()
        const back = await waitFor(
          () =>
            views.find(
              (view) =>
                view.phase === "up" && (view.generation ?? 0) > (up.generation ?? 0),
            ),
          (view) => view !== undefined,
          abort,
          "dead master to back off and recover",
        )
        assert.ok(back)
        assert.equal(back.port, row.localPort)
        assert.equal(
          views.some(
            (view) => view.phase === "backoff" && view.generation === up.generation,
          ),
          true,
        )
        assert.equal(await portHeld(row.localPort), true)
        assert.equal(healthCode(row.localPort), "200")

        const hosts = fakes.laptop.NESSA_FAKE_SSH_HOSTS
        const environmentFile = join(hosts, "box", "environment.json")
        const kept = readFileSync(environmentFile, "utf8")
        writeFileSync(
          environmentFile,
          JSON.stringify({
            ...(JSON.parse(kept) as Record<string, unknown>),
            refuse: "auth",
          }),
        )
        killMaster()
        await waitFor(
          () => views.find((view) => view.phase === "needsAuth"),
          (view) => view !== undefined,
          abort,
          "forward to stop at needsAuth",
        )
        await sleep(1_500)
        assert.equal(views.at(-1)?.phase, "needsAuth")
        assert.equal(await portHeld(row.localPort), true)

        writeFileSync(environmentFile, kept)
        child.writeStdin?.("retry\n")
        const retried = await waitFor(
          () =>
            views.find(
              (view) =>
                view.phase === "up" && (view.generation ?? 0) > (back.generation ?? 0),
            ),
          (view) => view !== undefined,
          abort,
          "Retry to bring forward back up",
        )
        assert.ok(retried)

        writeFileSync(
          environmentFile,
          JSON.stringify({
            ...(JSON.parse(kept) as Record<string, unknown>),
            refuse: "hang",
          }),
        )
        killMaster()
        await waitFor(
          () =>
            views.find(
              (view) =>
                view.phase === "starting" &&
                (view.generation ?? 0) > (retried.generation ?? 0),
            ),
          (view) => view !== undefined,
          abort,
          "stuck master to enter starting",
        )
        await sleep(2_000)
        assert.ok(masters().length > 0, "stuck master still running")
        assert.equal(views.at(-1)?.phase, "starting")
        writeFileSync(environmentFile, kept)

        child.writeStdin?.("remove\n")
        const removed = await waitFor(
          () => views.find((view) => Object.hasOwn(view, "removed")),
          (view) => view !== undefined,
          abort,
          "Remove to end stuck start",
        )
        assert.ok(removed)
        assert.equal(removed.removed, true)
        assert.equal(child.exitStatus(), undefined)
        assert.equal(await portHeld(row.localPort), false)
        assert.equal(masters().length, 0)

        child.writeStdin?.("exit\n")
        const exit = await child.exited
        assert.equal(exit.code, 0)
      } finally {
        if (child.exitStatus() === undefined) processes.signalGroup(child.pid, "SIGKILL")
        killMaster()
        rmSync(sockets, { recursive: true, force: true })
      }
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

      const listed = nessaHost("list")
      const hostsList = (listed.receipt?.hosts ?? []) as readonly {
        readonly name: string
        readonly added: boolean
        readonly resolves: string
      }[]
      assert.equal(listed.receipt?.ok, true)
      assert.equal(hostsList.map((row) => row.name).join(","), "box,walled")
      assert.equal(hostsList[0]?.added, false)
      assert.equal(hostsList[0]?.resolves, "nessa@box.test:22")

      const added = nessaHost("add", "box", "--bundle", bundle("0.0.1"))
      assert.equal(added.receipt?.ok, true)
      assert.equal(added.receipt?.version, "0.0.1")
      const gatewayId = added.receipt?.gatewayId as string
      const rows = (call("remote.list").items ?? []) as readonly RemoteRow[]
      assert.equal(rows.length, 1)
      assert.equal(rows[0].sshAlias, "box")
      assert.equal(rows[0].gatewayId, gatewayId)
      assert.ok(rows[0].buildVersion)
      assert.equal(JSON.stringify(rows).includes("credential"), false)

      const status = nessaHost("status", "box")
      assert.equal(status.receipt?.ok, true)
      assert.equal(status.receipt?.added, true)
      assert.equal(status.receipt?.matches, true)

      symlinkSync(
        join(fakes.laptop.NESSA_FAKE_SSH_HOSTS, "box"),
        join(fakes.laptop.NESSA_FAKE_SSH_HOSTS, "box-alt"),
      )
      const alias = nessaHost("add", "box-alt", "--bundle", bundle("0.0.1"))
      assert.equal(alias.receipt?.refusal, "already_added")
      assert.equal(((call("remote.list").items ?? []) as readonly unknown[]).length, 1)

      const broken = nessaHost(
        "update",
        "box",
        "--bundle",
        bundle("0.0.2", { broken: true }),
      )
      assert.equal(broken.receipt?.refusal, "health_failed_rolled_back")
      assert.notEqual(broken.status, 0)
      const afterRollback = fakes.status("box")
      assert.equal(afterRollback?.serving, true)
      assert.equal(afterRollback?.current, added.receipt?.installed)

      const updated = nessaHost("update", "box", "--bundle", bundle("0.0.3"))
      assert.equal(updated.receipt?.ok, true)
      assert.equal(updated.receipt?.version, "0.0.3")
      assert.equal(updated.receipt?.gatewayId, gatewayId)
      const uploads = join(boxHome, ".nessa/host/uploads")
      assert.equal(!existsSync(uploads) || readdirSync(uploads).length === 0, true)

      const again = nessaHost("add", "box", "--bundle", bundle("0.0.3"))
      assert.equal(again.receipt?.ok, true)
      assert.equal(((call("remote.list").items ?? []) as readonly unknown[]).length, 1)

      assert.ok(existsSync(holder), `no hold example at ${holder}`)
      await heldForward(rows[0])

      const openLines: string[] = []
      const opener = processes.spawn({
        command: nessa,
        args: ["host", "open", "box", "--json"],
        env: laptopEnvironment,
        tag,
        onStdoutLine: (line) => {
          openLines.push(line)
        },
      })
      await waitFor(
        () => existsSync(opened),
        (ready) => ready,
        abort,
        "host open to write sign-in link",
      )
      const link = readFileSync(opened, "utf8").trim()
      assert.match(link, /^http:\/\/127\.0\.0\.1:\d+\/#login=[0-9a-f]{64}$/)
      const pageCheck = processes.run(
        "curl",
        ["-s", "-o", "/dev/null", "-w", "%{http_code}", `${link.split("#")[0]}health`],
        laptopEnvironment,
        tag,
      )
      assert.equal(pageCheck.stdout, "200")

      processes.signal(opener.pid, "SIGINT")
      const openExit = await opener.exited
      const lastLine = openLines.at(-1) ?? ""
      const ended = lastLine.startsWith("{")
        ? (JSON.parse(lastLine) as { readonly ok?: boolean; readonly revoked?: string })
        : null
      assert.equal(openExit.code, 0)
      assert.equal(ended?.ok, true)
      assert.match(ended?.revoked ?? "", /^browser-/)

      const walled = nessaHost("add", "walled", "--bundle", bundle("0.0.3"))
      assert.equal(walled.receipt?.refusal, "forwarding_disabled")
      const stranger = nessaHost("add", "stranger", "--bundle", bundle("0.0.3"))
      assert.equal(stranger.receipt?.refusal, "needs_interactive_auth")
      assert.equal(((call("remote.list").items ?? []) as readonly unknown[]).length, 1)

      const hostsDir = fakes.laptop.NESSA_FAKE_SSH_HOSTS
      const boxEnvironment = readFileSync(
        join(hostsDir, "box", "environment.json"),
        "utf8",
      )
      writeFileSync(
        join(hostsDir, "box", "environment.json"),
        readFileSync(join(hostsDir, "walled", "environment.json"), "utf8"),
      )
      const elsewhere = nessaHost("remove", "box", "--uninstall")
      writeFileSync(join(hostsDir, "box", "environment.json"), boxEnvironment)
      assert.equal(elsewhere.receipt?.refusal, "wrongGateway")
      assert.equal(((call("remote.list").items ?? []) as readonly unknown[]).length, 1)
      assert.equal(
        existsSync(join(boxHome, ".config/systemd/user/nessa-host.service")),
        true,
      )

      const removed = nessaHost("remove", "box", "--uninstall")
      assert.equal(removed.receipt?.ok, true)
      assert.equal(((call("remote.list").items ?? []) as readonly unknown[]).length, 0)
      assert.equal(
        existsSync(join(boxHome, ".config/systemd/user/nessa-host.service")),
        false,
      )
      assert.equal(existsSync(join(boxHome, ".nessa/host/data")), true)

      const notAdded = nessaHost("update", "box", "--bundle", bundle("0.0.3"))
      assert.equal(notAdded.receipt?.refusal, "not_added")
    } finally {
      if (laptopGateway.exitStatus() === undefined) {
        processes.signalGroup(laptopGateway.pid, "SIGTERM")
        await laptopGateway.exited
      }
      fakes.stop()
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
