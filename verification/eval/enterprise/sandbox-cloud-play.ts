import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { systemProcesses, waitFor } from "../src/index.ts"
import { sandboxHostBinaries, type SandboxHostAnswer } from "./local-sandbox-host.ts"

const STORE = "5a5a5a5a-5a5a-5a5a-5a5a-5a5a5a5a5a5a"
const BOOTSTRAP = "nsb1.local-sandbox-host.bootstrap"
const STOP_GRACE_MS = 5_000
const CALL_TIMEOUT_MS = 30_000

export type FakeCloudHost = {
  call<T = unknown>(
    op: string,
    fields: Readonly<Record<string, unknown>>,
    abort: AbortSignal,
  ): Promise<SandboxHostAnswer<T>>
  close(): Promise<void>
}

export async function startFakeCloudHost(fake: "ec2" | "boat"): Promise<FakeCloudHost> {
  const { host } = sandboxHostBinaries(process.env)
  if (!existsSync(host)) {
    throw new Error(
      `nessa-local-sandbox-host is not built (cargo build -p nessa-sandbox --features contract-tests --bins): ${host}`,
    )
  }
  const processes = systemProcesses()
  const root = mkdtempSync(join(tmpdir(), `nessa-eval-${fake}-host-`))
  const waiting = new Map<number, (answer: SandboxHostAnswer) => void>()
  let nextId = 0

  const child = processes.spawn({
    command: host,
    args: ["--root", root, "--fake", fake],
    env: {
      PATH: process.env.PATH ?? "",
      NESSA_DEPLOYMENT__SANDBOX_2DBOOTSTRAP: BOOTSTRAP,
    },
    holdStdin: true,
    tag: `eval-fake-${fake}-host`,
    onStdoutLine(line) {
      if (!line.trim()) return
      let answer: SandboxHostAnswer
      try {
        answer = JSON.parse(line) as SandboxHostAnswer
      } catch {
        return
      }
      if (typeof answer.id === "number") {
        const settle = waiting.get(answer.id)
        if (settle) {
          waiting.delete(answer.id)
          settle(answer)
        }
      }
    },
  })

  void child.exited.then(() => {
    for (const settle of waiting.values()) settle({ error: "the host exited" })
    waiting.clear()
  })

  const call = async <T = unknown>(
    op: string,
    fields: Readonly<Record<string, unknown>>,
    abort: AbortSignal,
  ): Promise<SandboxHostAnswer<T>> => {
    if (child.exitStatus() !== undefined) {
      return { error: "the host exited" }
    }
    const id = ++nextId
    const limit = AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)])
    return new Promise<SandboxHostAnswer<T>>((resolve, reject) => {
      if (limit.aborted) {
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
        return
      }
      const onAbort = () => {
        waiting.delete(id)
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
      }
      limit.addEventListener("abort", onAbort, { once: true })
      waiting.set(id, (answer) => {
        limit.removeEventListener("abort", onAbort)
        resolve(answer as SandboxHostAnswer<T>)
      })
      child.writeStdin?.(`${JSON.stringify({ id, op, store: STORE, ...fields })}\n`)
    })
  }

  return {
    call,
    async close() {
      try {
        child.endStdin?.()
        let timer: ReturnType<typeof setTimeout> | undefined
        const done = await Promise.race([
          child.exited.then(() => true),
          new Promise<boolean>((resolve) => {
            timer = setTimeout(() => resolve(false), STOP_GRACE_MS)
          }),
        ])
        if (timer !== undefined) clearTimeout(timer)
        if (!done && child.exitStatus() === undefined && child.pid > 0) {
          processes.signalGroup(child.pid, "SIGKILL")
          await child.exited
        }
      } finally {
        rmSync(root, { recursive: true, force: true })
      }
    },
  }
}

type CloudInstance = {
  readonly id?: string
  readonly name?: string
  readonly token?: string
  readonly tags?: Readonly<Record<string, string>>
  readonly gone?: boolean
}

type CloudFields = {
  readonly conversation: string
  readonly deployment: string
  readonly generation: number
}

export type RetiredCheckContext = {
  readonly host: FakeCloudHost
  readonly g2: CloudFields
  readonly restoredName: string
  readonly named: (name: string | undefined) => Promise<readonly CloudInstance[]>
  readonly destroy: (fields: CloudFields) => Promise<void>
  readonly abort: AbortSignal
}

async function settles(
  host: FakeCloudHost,
  fields: CloudFields,
  wanted: readonly string[],
  abort: AbortSignal,
): Promise<string | undefined> {
  return waitFor(
    async () => (await host.call<string>("state", fields, abort)).ok,
    (state) => state !== undefined && wanted.includes(state),
    AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    `cloud sandbox state to reach ${wanted.join("|")}`,
  )
}

export async function lateCreateIsUndone({
  host,
  g2,
  restoredName,
  named,
  destroy,
  abort,
}: RetiredCheckContext): Promise<void> {
  await host.call("fault", { forgetTokens: true }, abort)
  try {
    await destroy(g2)
    await host.call("fault", { hide: restoredName }, abort)
    const late = await host.call("create", g2, abort)
    assert.equal(late.error, "refused:KeyRetired")
    assert.equal((await named(restoredName)).length, 2)
  } finally {
    await host
      .call("fault", { forgetTokens: false }, AbortSignal.timeout(5_000))
      .catch(() => {})
  }
}

export async function deletingReadsGone({
  host,
  g2,
  restoredName,
  named,
  destroy,
  abort,
}: RetiredCheckContext): Promise<void> {
  await host.call("fault", { deletionPolls: 1000 }, abort)
  try {
    const pending = await host.call<string>("destroy", g2, abort)
    assert.equal(pending.ok, "Uncertain")
    assert.equal((await host.call<string>("state", g2, abort)).ok, "gone")
    const refused = await host.call("create", g2, abort)
    assert.equal(refused.error, "refused:KeyRetired")
    assert.equal((await named(restoredName)).length, 1)
  } finally {
    await host
      .call("fault", { deletionPolls: 0 }, AbortSignal.timeout(5_000))
      .catch(() => {})
  }
  await destroy(g2)

  const g3: CloudFields = { ...g2, generation: 3 }
  const created = await host.call<{ readonly name: string }>("create", g3, abort)
  const made = created.ok?.name
  assert.ok(made, "g3 sandbox created")
  await host.call("fault", { refusedDeletes: 1 }, abort)
  let refusedDelete: SandboxHostAnswer<string>
  try {
    refusedDelete = await host.call<string>("destroy", g3, abort)
  } finally {
    await host
      .call("fault", { refusedDeletes: 0 }, AbortSignal.timeout(5_000))
      .catch(() => {})
  }
  assert.notEqual(refusedDelete.ok, "Confirmed")
  assert.equal((await host.call<string>("state", g3, abort)).ok, "gone")
  assert.equal((await named(made)).length, 1)

  const swept = await host.call<{ readonly destroyed?: readonly string[] }>(
    "leaderSweep",
    { conversation: g3.conversation, deployment: g3.deployment },
    abort,
  )
  assert.equal(swept.ok?.destroyed?.includes(made), true)
  assert.equal((await named(made)).length, 0)
}

function conversationId(chats: string, slot: number, chat: string): string {
  return `${chats}${chat}000-0000-4000-8000-${String(Math.abs(slot) % 1_000_000_000_000).padStart(12, "0")}`
}

export async function runCloudSandboxPlay(options: {
  readonly fake: "ec2" | "boat"
  readonly deployment: string
  readonly chats: string
  readonly slot: number
  readonly retiredStaysRetired: (ctx: RetiredCheckContext) => Promise<void>
  readonly abort: AbortSignal
}): Promise<void> {
  const { fake, deployment, chats, slot, retiredStaysRetired, abort } = options
  const host = await startFakeCloudHost(fake)
  try {
    const g1: CloudFields = {
      conversation: conversationId(chats, slot, "e"),
      deployment,
      generation: 1,
    }
    const g2: CloudFields = { ...g1, generation: 2 }
    const lost: CloudFields = {
      ...g1,
      conversation: conversationId(chats, slot, "f"),
    }
    const ours = async (): Promise<readonly CloudInstance[]> =>
      (
        (await host.call<readonly CloudInstance[]>("instances", {}, abort)).ok ?? []
      ).filter((instance) =>
        [g1.conversation, lost.conversation].some((chat) =>
          instance.name?.startsWith(`sbx-${chat}`),
        ),
      )

    await host.call("fault", { lag: 3 }, abort)
    const raced =
      (
        await host.call<readonly { readonly instance?: string }[]>(
          "race",
          { ...g1, count: 4 },
          abort,
        )
      ).ok ?? []
    await host.call("fault", { lag: 0 }, abort)
    const answers = new Set(raced.map((answer) => answer.instance))
    assert.equal(raced.length, 4)
    assert.equal(answers.size, 1)
    assert.equal(answers.has(undefined), false)

    const made = await ours()
    assert.equal(made.length, 1)
    const g1Name = made[0]!.name
    assert.ok(g1Name)
    assert.equal(made[0]!.token, g1Name)
    assert.equal(JSON.stringify(made[0]!.tags ?? {}).includes("nsb1."), false)

    await host.call("fault", { loseNext: true }, abort)
    const uncertain = await host.call("create", lost, abort)
    assert.ok(uncertain.error?.startsWith("uncertain:"))
    const lostState = (await host.call<string>("state", lost, abort)).ok
    assert.ok(lostState === "starting" || lostState === "running")
    const retried = await host.call<{ readonly instance: string; readonly name: string }>(
      "create",
      lost,
      abort,
    )
    assert.ok(retried.ok)
    const lostName = retried.ok.name
    const afterRetry = (await ours()).filter((instance) => instance.name === lostName)
    assert.equal(afterRetry.length, 1)
    assert.equal(afterRetry[0]!.id, retried.ok.instance)

    assert.equal(await settles(host, g1, ["running"], abort), "running")
    const environment = (
      await host.call<{
        readonly bootstrapDelivered?: boolean
        readonly names?: readonly string[]
      }>("environment", g1, abort)
    ).ok
    assert.equal(environment?.bootstrapDelivered, true)
    assert.equal(environment?.names?.includes("NESSA_RUNNER_EGRESS"), true)

    await host.call("write", { ...g1, path: "work.txt", text: "turn one" }, abort)
    const digest = (await host.call<string>("digest", g1, abort)).ok
    assert.ok(digest)

    await host.call("stop", g1, abort)
    assert.equal(await settles(host, g1, ["stopped"], abort), "stopped")
    await host.call("start", g1, abort)
    assert.equal(await settles(host, g1, ["running"], abort), "running")
    assert.equal((await host.call<string>("digest", g1, abort)).ok, digest)

    const shot = await host.call<unknown>("snapshot", g1, abort)
    assert.ok(shot.ok, `snapshot failed: ${shot.error}`)
    const restored = await host.call<{ readonly name: string }>(
      "restore",
      { ...g2, snapshot: shot.ok },
      abort,
    )
    assert.ok(restored.ok, `restore failed: ${restored.error}`)
    assert.equal(await settles(host, g2, ["running"], abort), "running")
    assert.equal((await host.call<string>("digest", g2, abort)).ok, digest)

    await host.call("stop", g1, abort)
    await settles(host, g1, ["stopped"], abort)
    assert.equal((await host.call<string>("state", g2, abort)).ok, "running")

    const destroy = async (fields: CloudFields) => {
      const destroyed = await host.call<string>("destroy", fields, abort)
      assert.equal(destroyed.ok, "Confirmed")
    }
    const named = async (name: string | undefined) =>
      (await ours()).filter((instance) => instance.name === name)

    await destroy(g1)
    await destroy(lost)
    assert.equal((await host.call("create", g1, abort)).error, "refused:KeyRetired")

    const before = (await named(g1Name)).length
    await host.call("fault", { hide: g1Name }, abort)
    const unlisted = await host.call("create", g1, abort)
    assert.equal(unlisted.error, "refused:KeyRetired")
    assert.equal((await named(g1Name)).length, before)

    await retiredStaysRetired({
      host,
      g2,
      restoredName: restored.ok.name,
      named,
      destroy,
      abort,
    })

    const left = (await ours()).filter((instance) => !instance.gone)
    assert.deepEqual(left, [])
    const listed = await host.call<readonly { readonly name: string }[]>(
      "listDeployment",
      { deployment },
      abort,
    )
    assert.equal(
      (listed.ok ?? []).some((entry) =>
        [g1Name, restored.ok!.name, lostName].includes(entry.name),
      ),
      false,
    )
    await host.call("deleteSnapshot", { snapshot: shot.ok }, abort)

    const chat = { conversation: conversationId(chats, slot, "a"), deployment }
    const at = (generation: number): CloudFields => ({ ...chat, generation })
    const leader = async <T = unknown>(
      op: string,
      fields: Readonly<Record<string, unknown>> = {},
    ): Promise<T> => {
      const answered = await host.call<T>(op, { ...chat, ...fields }, abort)
      if (answered.error) throw new Error(`${op}: ${answered.error}`)
      return answered.ok as T
    }
    const sweptUntil = async (state: string) =>
      waitFor(
        async () => {
          await leader("leaderSweep")
          return leader<{ readonly state: string; readonly snapshot?: unknown }>(
            "leaderRecord",
          )
        },
        (rec) => rec.state === state,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        `leader record to reach ${state}`,
      )
    const wake = async (generation: number) => {
      const woken = await leader<{ readonly generation: number }>("leaderWake")
      assert.equal(woken.generation, generation)
      assert.equal(await settles(host, at(generation), ["running"], abort), "running")
    }

    try {
      await wake(1)
      await leader("leaderHello")
      await host.call(
        "write",
        { ...at(1), path: "work.txt", text: "kept by the sleep" },
        abort,
      )
      const kept = (await host.call<string>("digest", at(1), abort)).ok
      const snapshot = await leader<unknown>("leaderSleep")
      await sweptUntil("asleep")

      await wake(2)
      await leader("leaderHello")
      await host.call(
        "write",
        { ...at(2), path: "work.txt", text: "lost with the runner" },
        abort,
      )
      await leader("leaderLosesRunner")
      const refused = await host.call("snapshot", at(2), abort)
      assert.ok(refused.error?.startsWith("unavailable:"))

      await leader("leaderWaits", { millis: 120_000 })
      const early = await leader<{
        readonly abandoned: readonly unknown[]
        readonly failed: readonly unknown[]
      }>("leaderSweep")
      assert.equal(early.abandoned.length, 0)
      assert.equal(early.failed.length, 0)
      assert.equal(
        (await leader<{ readonly state: string }>("leaderRecord")).state,
        "awake",
      )

      await leader("leaderWaits", { millis: 200_000 })
      const swept = await leader<{
        readonly abandoned: readonly unknown[]
        readonly failed: readonly unknown[]
      }>("leaderSweep")
      assert.equal(swept.abandoned.length, 1)
      assert.equal(swept.failed.length, 0)
      const stopping = await leader<{
        readonly state: string
        readonly snapshot?: unknown
      }>("leaderRecord")
      assert.equal(stopping.state, "stopping")
      assert.deepEqual(stopping.snapshot, snapshot)
      assert.equal(
        (await leader<readonly string[]>("leaderActions")).includes("RunnerGivenUp"),
        true,
      )
      assert.equal(await settles(host, at(2), ["stopped"], abort), "stopped")
      const asleep = await sweptUntil("asleep")
      assert.deepEqual(asleep.snapshot, snapshot)

      await wake(3)
      assert.equal((await host.call<string>("digest", at(3), abort)).ok, kept)
    } finally {
      for (const generation of [1, 2, 3]) {
        await host
          .call("destroy", at(generation), AbortSignal.timeout(5_000))
          .catch(() => {})
      }
    }
  } finally {
    await host.close()
  }
}
