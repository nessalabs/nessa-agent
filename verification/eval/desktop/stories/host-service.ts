import assert from "node:assert/strict"
import { createHash, randomBytes } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { gateway, story, systemProcesses } from "../../src/index.ts"
import { hostBundle, installShim } from "../host-service/fake-hosts.ts"

const here = dirname(fileURLToPath(import.meta.url))
const hostServiceDir = join(here, "..", "host-service")

type ServiceListening = {
  readonly socket: string
  readonly tcp: string
  readonly gatewayId: string
  readonly pid: number
}

type ServiceReceipt = {
  readonly ok?: boolean
  readonly current?: string | null
  readonly version?: string
  readonly previous?: string
  readonly running?: string
  readonly serving?: boolean
  readonly needsRepair?: boolean
  readonly listening?: ServiceListening
  readonly gatewayId?: string
  readonly credential?: string
  readonly credentialId?: string
  readonly refusal?: string
  readonly kept?: readonly string[]
}

export default story(
  {
    rule: "HOSTSVC-001",
    scenario: "host-service-install-rollback-repair-and-purge",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world }) => {
    const processes = systemProcesses()
    const nessa = gatewayExecutable(undefined, process.env, repoRoot, "stress")
    assert.ok(existsSync(nessa), `no nessa binary at ${nessa}`)

    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-host-service-"))
    const home = join(scratch, "home")
    const runtimeDirectory = join(scratch, "run")
    const bin = join(scratch, "bin")
    for (const directory of [home, runtimeDirectory, bin]) {
      mkdirSync(directory, { recursive: true, mode: 0o700 })
    }
    const systemctl = installShim(
      bin,
      "systemctl",
      join(hostServiceDir, "fake-systemctl.ts"),
    )
    writeFileSync(join(bin, "loginctl"), "#!/bin/sh\necho yes\n", { mode: 0o755 })
    writeFileSync(join(scratch, "machine-id"), "")

    const environment: Record<string, string> = {
      PATH: `${bin}:${process.env.PATH ?? ""}`,
      HOME: home,
      USER: "nessa-host-test",
      XDG_RUNTIME_DIR: runtimeDirectory,
      NESSA_SYSTEMCTL_PROGRAM: systemctl,
      NESSA_LOGINCTL_PROGRAM: join(bin, "loginctl"),
    }
    const uploads = join(home, ".nessa/host/uploads")
    mkdirSync(uploads, { recursive: true, mode: 0o700 })

    const tag = `eval-host-service-${world.id}`

    function service(
      action: string,
      ...flags: readonly string[]
    ): {
      readonly receipt: ServiceReceipt | null
      readonly status: number | null
      readonly stderr: string
      readonly nonce: string
    } {
      const nonce = randomBytes(8).toString("hex")
      const result = processes.run(
        nessa,
        ["service", action, "--nonce", nonce, ...flags],
        environment,
        tag,
      )
      const line = result.stdout
        .split("\n")
        .find((text) => text.startsWith(`NESSA-RECEIPT ${nonce} `))
      const receipt = line
        ? (JSON.parse(line.slice(`NESSA-RECEIPT ${nonce} `.length)) as ServiceReceipt)
        : null
      return { receipt, status: result.status, stderr: result.stderr, nonce }
    }

    function bundle(version: string, { broken = false } = {}) {
      const archive = hostBundle(scratch, nessa, version, {
        broken,
        outputDir: uploads,
      })
      const sha256 = createHash("sha256").update(readFileSync(archive)).digest("hex")
      return { archive, sha256, version }
    }

    function install(item: {
      readonly archive: string
      readonly sha256: string
      readonly version: string
    }) {
      const staged = service(
        "stage",
        "--archive",
        item.archive,
        "--sha256",
        item.sha256,
        "--version",
        item.version,
      )
      assert.equal(staged.receipt?.ok, true, `stage ${item.version}: ${staged.stderr}`)
      const name = staged.receipt?.version ?? ""
      const activated = service("activate", "--version", name)
      return { name, activated }
    }

    function health(listening: ServiceListening) {
      const socket = processes.run(
        "curl",
        ["-sS", "--unix-socket", listening.socket, "http://nessa/health"],
        environment,
        tag,
      )
      const tcp = processes.run(
        "curl",
        ["-sS", `http://${listening.tcp}/health`],
        environment,
        tag,
      )
      return { socket: socket.status === 0, tcp: tcp.status === 0 }
    }

    function callAs(listening: ServiceListening, credentialFile: string) {
      const [host, port] = listening.tcp.split(":")
      return processes.run(
        nessa,
        ["doctor", "--credential-file", credentialFile],
        {
          ...environment,
          NESSA_HOST: host,
          NESSA_PORT: port,
          NESSA_STAGE: "prod",
          NESSA_DATA_DIR: join(home, ".nessa/host/data"),
        },
        tag,
      )
    }

    try {
      const before = service("status")
      assert.equal(before.receipt?.ok, true, "status before install")
      assert.equal(before.receipt?.current, null, "current before install is null")

      const first = install(bundle("0.0.1"))
      assert.equal(first.activated.receipt?.ok, true, "activate 0.0.1")
      const status = service("status").receipt
      assert.equal(status?.current, first.name, "status current after install")
      assert.equal(status?.serving, true, "status serving after install")
      assert.equal(status?.needsRepair, false, "status needsRepair false after install")

      const listening = status?.listening
      assert.ok(listening, "listening info present after install")
      const answers = health(listening)
      assert.equal(answers.socket, true, "health over unix socket")
      assert.equal(answers.tcp, true, "health over TCP")
      assert.equal(
        existsSync(join(home, ".nessa/host/receipts", `${first.activated.nonce}.json`)),
        true,
        "activate receipt kept on disk",
      )

      const identity = service("identity").receipt
      assert.equal(
        identity?.gatewayId,
        listening.gatewayId,
        "identity names the running gateway",
      )

      const issued = service(
        "credential",
        "--gateway",
        identity?.gatewayId ?? "",
        "--client",
        "laptop",
      )
      assert.equal(issued.receipt?.ok, true, "credential issued")
      assert.ok(issued.receipt?.credential, "credential value present")

      const kept = JSON.parse(
        readFileSync(join(home, ".nessa/host/receipts", `${issued.nonce}.json`), "utf8"),
      ) as {
        readonly operation?: string
        readonly arguments?: { readonly client?: string }
        readonly initiator?: { readonly user?: string }
        readonly before?: { readonly state?: { readonly current?: string } }
        readonly outcome?: { readonly ok?: boolean; readonly credentialId?: string }
      }
      assert.equal(kept.operation, "credential")
      assert.equal(kept.arguments?.client, "laptop")
      assert.equal(kept.initiator?.user, "nessa-host-test")
      assert.equal(kept.before?.state?.current, first.name)
      assert.equal(kept.outcome?.ok, true)
      assert.equal(kept.outcome?.credentialId, issued.receipt?.credentialId)
      assert.equal(
        JSON.stringify(kept).includes(issued.receipt?.credential ?? "-"),
        false,
        "kept receipt must not contain the credential secret",
      )

      const wrong = service(
        "credential",
        "--gateway",
        "gw-somebody-else",
        "--client",
        "laptop",
      )
      assert.equal(wrong.receipt?.refusal, "wrong_gateway")

      const firstFile = join(scratch, "first.credential")
      writeFileSync(firstFile, issued.receipt?.credential ?? "", { mode: 0o600 })
      const firstCall = callAs(listening, firstFile)
      assert.equal(
        firstCall.status,
        0,
        `issued credential signs in: ${firstCall.stderr || firstCall.stdout}`,
      )

      const again = service(
        "credential",
        "--gateway",
        identity?.gatewayId ?? "",
        "--client",
        "laptop",
      )
      assert.equal(again.receipt?.ok, true, "credential issued again")

      const revokedCall = callAs(listening, firstFile)
      assert.notEqual(revokedCall.status, 0, "earlier credential for client is revoked")

      const secondFile = join(scratch, "second.credential")
      writeFileSync(secondFile, again.receipt?.credential ?? "", { mode: 0o600 })
      const secondCall = callAs(listening, secondFile)
      assert.equal(
        secondCall.status,
        0,
        `new credential signs in: ${secondCall.stderr || secondCall.stdout}`,
      )
      assert.match(
        again.receipt?.credentialId ?? "",
        /^host-client:laptop:/,
        "host credential id carries the client key",
      )
      const [tcpHost, tcpPort] = listening.tcp.split(":")
      const listed = processes.run(
        nessa,
        ["call", "credentials.list", "--params", "{}", "--credential-file", secondFile],
        {
          ...environment,
          NESSA_HOST: tcpHost,
          NESSA_PORT: tcpPort,
          NESSA_STAGE: "prod",
          NESSA_DATA_DIR: join(home, ".nessa/host/data"),
        },
        tag,
      )
      assert.equal(
        listed.status,
        0,
        `host credential lists credentials as owner: ${listed.stderr || listed.stdout}`,
      )
      const credentials = (
        JSON.parse(listed.stdout) as {
          readonly items: readonly {
            readonly id: string
            readonly principalId: string
            readonly revokedAtSeconds: number | null
          }[]
        }
      ).items
      const currentCredential = credentials.find(
        (entry) => entry.id === again.receipt?.credentialId,
      )
      assert.equal(
        currentCredential?.principalId,
        "surface:nessa-panel",
        "host credential acts as the catalogue owner (surface:nessa-panel)",
      )
      assert.equal(
        credentials.some((entry) => entry.principalId.startsWith("host-client:")),
        false,
        "no separate host-client principal is minted",
      )
      assert.equal(
        credentials.filter(
          (entry) =>
            entry.id.startsWith("host-client:laptop:") && entry.revokedAtSeconds === null,
        ).length,
        1,
        "only one live credential remains for the client key",
      )

      const marker = join(home, ".nessa/host/data/host-service-marker")
      writeFileSync(marker, "kept")
      const broken = install(bundle("0.0.2", { broken: true }))
      assert.equal(broken.activated.receipt?.refusal, "health_failed_rolled_back")

      const afterRollback = service("status").receipt
      assert.equal(afterRollback?.current, first.name)
      assert.equal(afterRollback?.serving, true)
      assert.equal(afterRollback?.needsRepair, false)
      assert.equal(existsSync(marker), true, "data written before failed update is kept")

      const third = install(bundle("0.0.3"))
      assert.equal(third.activated.receipt?.ok, true)
      assert.equal(third.activated.receipt?.previous, first.name)
      assert.equal(existsSync(marker), true, "data carried into 0.0.3")
      const now = service("status").receipt
      assert.ok(now?.listening, "status has listening pid on 0.0.3")

      const second = processes.run(
        join(home, ".nessa/host/current/nessa"),
        ["server", "--provision-local"],
        {
          ...environment,
          NESSA_STAGE: "prod",
          NESSA_HOST: "127.0.0.1",
          NESSA_PORT: "0",
          NESSA_DATA_DIR: join(home, ".nessa/host/data"),
        },
        tag,
      )
      assert.equal(second.status, 29, "second gateway on same data exits 29")
      assert.ok(
        second.stderr.includes("namespace_in_use"),
        "second gateway reports namespace_in_use",
      )
      assert.equal(
        service("status").receipt?.listening?.pid,
        now.listening.pid,
        "running gateway pid untouched",
      )

      processes.signal(now.listening.pid, "SIGKILL")
      const repaired = service("repair")
      assert.equal(repaired.receipt?.ok, true)
      assert.equal(repaired.receipt?.running, third.name)

      const pruned = service("prune")
      assert.equal(pruned.receipt?.ok, true)
      assert.ok(pruned.receipt?.kept?.includes(third.name))

      const removed = service("uninstall")
      assert.equal(removed.receipt?.ok, true)
      assert.equal(
        existsSync(join(home, ".nessa/host/data")),
        true,
        "uninstall without --purge keeps data",
      )
      assert.equal(
        existsSync(join(home, ".config/systemd/user/nessa-host.service")),
        false,
        "uninstall removes systemd unit",
      )

      const back = service("repair")
      assert.equal(back.receipt?.ok, true)
      assert.equal(back.receipt?.running, third.name)
      assert.equal(existsSync(marker), true)

      const purged = service("uninstall", "--purge")
      const purgeReceipt = JSON.parse(
        readFileSync(join(home, ".nessa/host/receipts", `${purged.nonce}.json`), "utf8"),
      ) as {
        readonly before?: {
          readonly state?: { readonly current?: string }
          readonly versions?: readonly string[]
        }
        readonly after?: { readonly state?: unknown }
      }
      assert.equal(purgeReceipt.before?.state?.current, third.name)
      assert.ok(purgeReceipt.before?.versions?.includes(third.name))
      assert.equal(purgeReceipt.after?.state, null)
      assert.equal(purged.receipt?.ok, true)
      assert.equal(
        existsSync(join(home, ".nessa/host/data")),
        false,
        "uninstall --purge removes data",
      )
    } finally {
      processes.run(systemctl, ["--user", "stop", "nessa-host.service"], environment, tag)
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
