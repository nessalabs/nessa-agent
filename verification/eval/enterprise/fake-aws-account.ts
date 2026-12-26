import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { systemProcesses } from "../src/process.ts"
import { waitFor } from "../src/wait.ts"

const START_TIMEOUT_MS = 15_000
const STOP_TIMEOUT_MS = 5_000

export const AWS_PROFILE = "eval-team"
export const AWS_RELEASE = "9.9.9"
export const AWS_ZONE = { id: "ZSTRESS0001", name: "stress.example.com" } as const
export const AWS_PUBLIC_ADDRESS = "203.0.113.10"

export type FakeAwsStack = {
  readonly name: string
  readonly status: string
  readonly protected?: boolean
  readonly tags?: Readonly<Record<string, string>>
  readonly parameters?: Readonly<Record<string, string>>
}

export type FakeAwsState = {
  readonly executions: number
  readonly plans: number
  readonly planned?: Readonly<Record<string, string>>
  readonly stacks: readonly FakeAwsStack[]
}

export type FakeAwsAccount = {
  readonly endpoint: string
  readonly region: string
  readonly profile: string
  environment(): Record<string, string>
  state(): Promise<FakeAwsState>
  settle(outcome: "done" | "undone"): Promise<boolean>
  reset(): Promise<void>
  point(name: string): Promise<void>
  close(): Promise<void>
}

export async function startFakeAwsAccount(abort: AbortSignal): Promise<FakeAwsAccount> {
  const binary =
    process.env.NESSA_FAKE_CLOUDFORMATION ??
    join(repoRoot, "target/debug/nessa-fake-cloudformation")
  if (!existsSync(binary))
    throw new Error(
      `build nessa-fake-cloudformation first (cargo build -p nessa-aws-setup --features fake --bins): ${binary}`,
    )

  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-aws-"))
  const processes = systemProcesses()
  const child = processes.spawn({
    command: binary,
    args: [
      "--host-image",
      "ami-0123456789abcdef0",
      "--zone",
      `${AWS_ZONE.id}=${AWS_ZONE.name}`,
    ],
    env: { PATH: process.env.PATH ?? "" },
    tag: "eval-aws-account",
    holdStdin: true,
  })

  const stopChild = async () => {
    if (child.pid <= 0 || child.exitStatus() !== undefined) return
    processes.signalGroup(child.pid, "SIGTERM")
    let timer: ReturnType<typeof setTimeout> | undefined
    try {
      await Promise.race([
        child.exited,
        new Promise<void>((resolve) => {
          timer = setTimeout(resolve, STOP_TIMEOUT_MS)
        }),
      ])
    } finally {
      if (timer !== undefined) clearTimeout(timer)
    }
    if (child.exitStatus() === undefined) {
      processes.signalGroup(child.pid, "SIGKILL")
      await child.exited
    }
  }

  try {
    const started = await waitFor(
      async () => {
        if (child.exitStatus() !== undefined)
          throw new Error(`nessa-fake-cloudformation exited early:\n${child.output()}`)
        const line = child.output().split("\n")[0]?.trim() ?? ""
        if (!line.startsWith("{") || !line.endsWith("}")) return null
        try {
          return JSON.parse(line) as {
            readonly endpoint: string
            readonly region: string
            readonly accessKey: string
            readonly secretKey: string
          }
        } catch {
          return null
        }
      },
      (parsed) => parsed !== null,
      AbortSignal.any([abort, AbortSignal.timeout(START_TIMEOUT_MS)]),
      "nessa-fake-cloudformation to print its endpoint",
    )
    if (!started) throw new Error("nessa-fake-cloudformation printed no endpoint")

    const home = join(directory, "aws")
    mkdirSync(home, { recursive: true })
    const config = join(home, "config")
    const credentials = join(home, "credentials")
    const standIn = join(home, "stand-in.json")
    writeFileSync(
      config,
      `[profile ${AWS_PROFILE}]\nregion = ${started.region}\n\n[profile no-region]\n`,
      "utf8",
    )
    writeFileSync(
      credentials,
      [AWS_PROFILE, "no-region"]
        .map(
          (name) =>
            `[${name}]\naws_access_key_id = ${started.accessKey}\naws_secret_access_key = ${started.secretKey}\n`,
        )
        .join("\n"),
      { mode: 0o600 },
    )
    writeFileSync(
      standIn,
      JSON.stringify({
        endpoint: started.endpoint,
        version: AWS_RELEASE,
        bundleUrl: "https://example.invalid/nessa-host.tar.zst",
        bundleSha256: "ab".repeat(32),
        sandboxArchiveUrl: "https://example.invalid/nessa-sandbox.tar.gz",
        sandboxArchiveSha256: "cd".repeat(32),
      }),
      "utf8",
    )

    const control = async (path: string, body?: string) => {
      const response = await fetch(`${started.endpoint}/__fake/${path}`, {
        method: body === undefined ? "GET" : "POST",
        body,
      })
      if (!response.ok)
        throw new Error(`fake CloudFormation answered ${response.status} to ${path}`)
      return response.text()
    }

    return {
      endpoint: started.endpoint,
      region: started.region,
      profile: AWS_PROFILE,
      environment: () => ({
        NESSA_AWS_STAND_IN: standIn,
        AWS_CONFIG_FILE: config,
        AWS_SHARED_CREDENTIALS_FILE: credentials,
        AWS_LOGIN_CACHE_DIRECTORY: join(home, "login", "cache"),
      }),
      state: async () => JSON.parse(await control("state")) as FakeAwsState,
      settle: async (outcome) => (await control("settle", outcome)) === "true",
      reset: async () => {
        await control("reset", "")
      },
      point: async (name) => {
        await control("point", name)
      },
      async close() {
        try {
          await stopChild()
        } finally {
          rmSync(directory, { recursive: true, force: true })
        }
      },
    }
  } catch (error) {
    try {
      await stopChild()
    } finally {
      rmSync(directory, { recursive: true, force: true })
    }
    throw error
  }
}
