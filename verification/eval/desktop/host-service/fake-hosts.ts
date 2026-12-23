import { randomBytes } from "node:crypto"
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { zstdCompressSync } from "node:zlib"
import { systemProcesses } from "../../src/process.ts"

const here = dirname(fileURLToPath(import.meta.url))

export type FakeHosts = {
  readonly bin: string
  readonly homes: Readonly<Record<string, string>>
  readonly laptop: {
    readonly NESSA_SSH_PROGRAM: string
    readonly NESSA_FAKE_SSH_HOSTS: string
  }
  status(alias: string): Record<string, unknown> | null
  stop(): void
}

export function installShim(bin: string, name: string, scriptPath: string): string {
  const target = join(bin, name)
  writeFileSync(target, `#!/bin/sh\nexec "${process.execPath}" "${scriptPath}" "$@"\n`, {
    mode: 0o755,
  })
  return target
}

export function fakeHosts(
  scratch: string,
  aliases: Readonly<Record<string, string | null>>,
): FakeHosts {
  const processes = systemProcesses()
  const bin = join(scratch, "bin")
  const hosts = join(scratch, "hosts")
  for (const directory of [bin, hosts]) {
    mkdirSync(directory, { recursive: true, mode: 0o700 })
  }
  const systemctl = installShim(bin, "systemctl", join(here, "fake-systemctl.ts"))
  const ssh = installShim(bin, "ssh", join(here, "fake-ssh.ts"))
  writeFileSync(join(bin, "loginctl"), "#!/bin/sh\necho yes\n", { mode: 0o755 })
  const homes: Record<string, string> = {}
  for (const [alias, refuse] of Object.entries(aliases)) {
    const home = join(hosts, alias, "home")
    const run = join(hosts, alias, "run")
    mkdirSync(home, { recursive: true, mode: 0o700 })
    mkdirSync(run, { recursive: true, mode: 0o700 })
    writeFileSync(
      join(hosts, alias, "environment.json"),
      JSON.stringify({
        env: {
          PATH: `${bin}:${process.env.PATH ?? ""}`,
          HOME: home,
          USER: `nessa-${alias}`,
          XDG_RUNTIME_DIR: run,
          NESSA_SYSTEMCTL_PROGRAM: systemctl,
          NESSA_LOGINCTL_PROGRAM: join(bin, "loginctl"),
        },
        ...(refuse ? { refuse } : {}),
      }),
    )
    homes[alias] = home
  }
  const environmentOf = (alias: string): Record<string, string> =>
    (
      JSON.parse(readFileSync(join(hosts, alias, "environment.json"), "utf8")) as {
        readonly env: Record<string, string>
      }
    ).env
  return {
    bin,
    homes,
    laptop: { NESSA_SSH_PROGRAM: ssh, NESSA_FAKE_SSH_HOSTS: hosts },
    status(alias: string) {
      if (!Object.hasOwn(homes, alias)) return null
      const nonce = randomBytes(8).toString("hex")
      const result = processes.run(
        join(homes[alias], ".nessa/host/current/nessa"),
        ["service", "status", "--nonce", nonce],
        environmentOf(alias),
        `eval-fake-hosts-${process.pid}`,
      )
      const line = result.stdout
        .split("\n")
        .find((text) => text.startsWith(`NESSA-RECEIPT ${nonce} `))
      return line
        ? (JSON.parse(line.slice(`NESSA-RECEIPT ${nonce} `.length)) as Record<
            string,
            unknown
          >)
        : null
    },
    stop() {
      for (const alias of Object.keys(homes)) {
        processes.run(
          systemctl,
          ["--user", "stop", "nessa-host.service"],
          environmentOf(alias),
          `eval-fake-hosts-stop-${process.pid}`,
        )
      }
    },
  }
}

export function hostBundle(
  scratch: string,
  nessa: string,
  version: string,
  { broken = false, outputDir = scratch }: { broken?: boolean; outputDir?: string } = {},
): string {
  const processes = systemProcesses()
  const tree = join(scratch, `runtime-${version}`)
  mkdirSync(tree, { recursive: true })
  const program = join(tree, "nessa")
  if (broken) copyFileSync("/bin/false", program)
  else {
    const stripped = processes.run(
      "strip",
      ["-o", program, nessa],
      { PATH: process.env.PATH ?? "" },
      `eval-host-bundle-${process.pid}`,
    )
    if (stripped.status !== 0) throw new Error(`strip failed: ${stripped.stderr}`)
  }
  chmodSync(program, 0o755)
  writeFileSync(join(tree, "version.txt"), version)
  for (const name of ["nessa-mcp", "node"]) {
    writeFileSync(join(tree, name), "#!/bin/sh\nexit 0\n", { mode: 0o755 })
  }
  for (const agent of ["claude", "codex"]) {
    for (const name of [`${agent}-agent-acp`, `${agent}-acp`]) {
      const entry = join(
        tree,
        `${agent}-acp/node_modules/@agentclientprotocol/${name}/dist`,
      )
      mkdirSync(entry, { recursive: true })
      writeFileSync(join(entry, "index.js"), "")
    }
  }
  const tarPath = join(scratch, `nessa-host-${version}.tar`)
  const tar = processes.run(
    "tar",
    ["-C", tree, "-cf", tarPath, "."],
    { PATH: process.env.PATH ?? "" },
    `eval-host-bundle-${process.pid}`,
  )
  if (tar.status !== 0) throw new Error(`tar failed: ${tar.stderr}`)
  const archive = join(outputDir, `nessa-host-${version}.tar.zst`)
  writeFileSync(archive, zstdCompressSync(readFileSync(tarPath)))
  return archive
}

export function nessaHost(
  nessa: string,
  env: Readonly<Record<string, string>>,
  ...args: readonly string[]
): {
  readonly receipt: Record<string, unknown> | null
  readonly status: number | null
  readonly stderr: string
} {
  const result = systemProcesses().run(
    nessa,
    ["host", ...args, "--json"],
    env,
    `eval-nessa-host-${process.pid}`,
  )
  const last = result.stdout.trim().split("\n").at(-1) ?? ""
  const receipt = last.startsWith("{")
    ? (JSON.parse(last) as Record<string, unknown>)
    : null
  return { receipt, status: result.status, stderr: result.stderr.slice(-2000) }
}
