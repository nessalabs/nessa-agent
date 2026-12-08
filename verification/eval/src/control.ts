import {
  appendFileSync,
  mkdirSync,
  readFileSync,
  renameSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import type { ChildProcessHandle, WarpKind } from "./api.ts"
import type { Timer } from "./time.ts"

export type Ack = {
  readonly pid: number
  readonly features: readonly string[]
  readonly clock: number
  readonly faults: number
  readonly refused: readonly string[]
}

export type Applied = { readonly clock: number; readonly faults: number }

export type FaultsFile = Readonly<Record<string, unknown>> & { readonly seq: number }

const POLL_MS = 10

function isAck(value: unknown): value is Ack {
  if (typeof value !== "object" || value === null) return false
  const shape = value as Record<string, unknown>
  return (
    typeof shape.pid === "number" &&
    Array.isArray(shape.features) &&
    typeof shape.clock === "number" &&
    typeof shape.faults === "number" &&
    Array.isArray(shape.refused)
  )
}

export function readAck(controlDir: string, process: string): Ack | undefined {
  let text: string
  try {
    text = readFileSync(join(controlDir, "seen", `${process}.json`), "utf8")
  } catch {
    return undefined
  }
  try {
    const value: unknown = JSON.parse(text)
    return isAck(value) ? value : undefined
  } catch {
    return undefined
  }
}

export type Participant = {
  readonly name: string
  readonly child: ChildProcessHandle
}

export class AckRefused extends Error {
  readonly refused: readonly string[]

  constructor(process: string, refused: readonly string[]) {
    super(`${process} refused: ${refused.join(", ")}`)
    this.name = "AckRefused"
    this.refused = refused
  }
}

export type Control = {
  readonly dir: string
  applied(): Applied
  totals(): { readonly monoMs: number; readonly wallMs: number }
  warp(kind: WarpKind, ms: number): number
  faults(
    change: (current: Readonly<Record<string, unknown>>) => Record<string, unknown>,
  ): number
  register(participant: Participant): void
  participants(): readonly Participant[]
  covered(participant: Participant, applied: Applied, abort?: AbortSignal): Promise<Ack>
  caughtUp(participant: Participant, abort?: AbortSignal): Promise<Ack>
  everyone(applied: Applied, abort?: AbortSignal): Promise<void>
}

export function createControl(
  dir: string,
  timer: Timer,
  waitMs: number = 30_000,
): Control {
  mkdirSync(join(dir, "seen"), { recursive: true })
  let clock = 0
  let monoMs = 0
  let wallMs = 0
  let faults: FaultsFile = { seq: 0 }
  const registered = new Map<string, Participant>()

  const covered = async (
    participant: Participant,
    target: Applied,
    abort?: AbortSignal,
  ): Promise<Ack> => {
    const started = timer.now()
    for (;;) {
      if (participant.child.exitStatus() !== undefined)
        throw new Error(`${participant.name} exited before it acknowledged`)
      const ack = readAck(dir, participant.name)
      if (ack !== undefined && ack.pid === participant.child.pid) {
        if (ack.faults >= target.faults && ack.refused.length > 0)
          throw new AckRefused(participant.name, ack.refused)
        if (ack.clock >= target.clock && ack.faults >= target.faults) return ack
      }
      if (abort?.aborted) throw new Error(`stopped waiting for ${participant.name}`)
      if (timer.now() - started > waitMs)
        throw new Error(
          `${participant.name} did not acknowledge clock ${target.clock} and faults ${target.faults}: ${JSON.stringify(ack ?? null)}`,
        )
      await timer.sleep(POLL_MS, abort)
    }
  }

  const live = () =>
    [...registered.values()].filter(
      (participant) => participant.child.exitStatus() === undefined,
    )

  const current = (participant: Participant) =>
    registered.get(participant.name) === participant &&
    participant.child.exitStatus() === undefined

  const applied = (): Applied => ({ clock, faults: faults.seq })

  return {
    dir,
    applied,
    totals: () => ({ monoMs, wallMs }),
    warp(kind, ms) {
      if (!Number.isInteger(ms) || ms <= 0)
        throw new Error(`a warp moves forward by whole ms, not ${ms}`)
      clock += 1
      monoMs += ms
      if (kind === "wall") wallMs += ms
      appendFileSync(
        join(dir, "clock.jsonl"),
        `${JSON.stringify({ seq: clock, kind, byMs: ms, monoMs, wallMs })}\n`,
      )
      return clock
    },
    faults(change) {
      const { seq: _seq, ...current } = faults
      faults = { ...change(current), seq: faults.seq + 1 }
      const partial = join(dir, `faults.json.${process.pid}.partial`)
      writeFileSync(partial, JSON.stringify(faults))
      renameSync(partial, join(dir, "faults.json"))
      return faults.seq
    },
    register(participant) {
      registered.set(participant.name, participant)
    },
    participants: live,
    covered,
    async caughtUp(participant, abort) {
      for (;;) {
        const target = applied()
        const ack = await covered(participant, target, abort)
        const now = applied()
        if (now.clock === target.clock && now.faults === target.faults) return ack
      }
    },
    async everyone(target, abort) {
      if (registered.size === 0)
        throw new Error(
          "no process in this world reads its control folder, so nothing would apply the change",
        )
      await Promise.all(
        live().map(async (participant) => {
          try {
            await covered(participant, target, abort)
          } catch (error) {
            if (current(participant)) throw error
          }
        }),
      )
    },
  }
}
