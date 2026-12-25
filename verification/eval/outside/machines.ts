import { randomBytes } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { systemProcesses } from "../src/process.ts"

export type Cloud = "boat" | "modal" | "lambda"

export type MachineSettings = {
  readonly most: number | null
  readonly startSeconds: number
  readonly stopSeconds: number
}

export type Order = {
  readonly cloud: Cloud
  readonly shape: string
  readonly name: string
  readonly region: string | null
  readonly tags: Readonly<Record<string, string>>
  readonly endsAfterMs: number | null
}

export type Machine = Order & {
  readonly id: string
  readonly place: number
  readonly madeAtMs: number
  readonly readyAtMs: number
  readonly stopped: boolean
  readonly endsAtMs: number | null
}

export type MachineState = "starting" | "ready" | "stopping" | "gone"

export type Command = {
  readonly argv: readonly string[]
  readonly input: Buffer
  readonly timeMs: number
  readonly keep: number
}

export type Kept = { readonly bytes: Buffer; readonly cut: boolean }

export type Ended = {
  readonly code: number
  readonly stdout: Kept
  readonly stderr: Kept
  readonly timedOut: boolean
}

export const AS_RELEASED: MachineSettings = {
  most: null,
  startSeconds: 0,
  stopSeconds: 0,
}

const PLACES = 250

const LONGEST_WAIT_MS = 2 ** 31 - 1
const OUTPUT_ENDS_MS = 500

export function stateOf(
  { readyAtMs, stopped, endsAtMs }: Machine,
  nowMs: number,
): MachineState {
  if (nowMs >= (endsAtMs ?? Infinity)) return "gone"
  if (stopped) return "stopping"
  return nowMs < readyAtMs ? "starting" : "ready"
}

const processes = systemProcesses()

function keeper(most: number) {
  const parts: Buffer[] = []
  let room = most
  let cut = false
  return {
    take(chunk: Buffer) {
      const part = chunk.subarray(0, room)
      cut ||= part.length < chunk.length
      room -= part.length
      parts.push(part)
    },
    kept: (): Kept => ({ bytes: Buffer.concat(parts), cut }),
  }
}

export class PretendMachines {
  private readonly folder: string
  private readonly nowMs: () => number
  private machines: readonly Machine[]
  private readonly settingsNow: () => MachineSettings
  private readonly commands = new Map<number, string>()
  private nextEnd: NodeJS.Timeout | undefined

  constructor(
    folder: string,
    nowMs: () => number,
    settings: () => MachineSettings = () => AS_RELEASED,
  ) {
    this.folder = folder
    this.nowMs = nowMs
    this.settingsNow = settings
    mkdirSync(folder, { recursive: true, mode: 0o700 })
    this.machines = existsSync(this.book)
      ? (JSON.parse(readFileSync(this.book, "utf8")) as Machine[])
      : []
    this.endsInTime()
  }

  private get book(): string {
    return join(this.folder, "machines.json")
  }

  private keep(machines: readonly Machine[]): void {
    this.machines = machines
    writeFileSync(`${this.book}.new`, JSON.stringify(machines, null, 2))
    renameSync(`${this.book}.new`, this.book)
    this.endsInTime()
  }

  private endsInTime(): void {
    clearTimeout(this.nextEnd)
    const nowMs = this.nowMs()
    this.clear()
    const ends = this.machines
      .map(({ endsAtMs }) => endsAtMs ?? Infinity)
      .filter((endsAtMs) => endsAtMs > nowMs)
    const nextMs = Math.min(...ends) - nowMs
    if (nextMs === Infinity) return
    this.nextEnd = setTimeout(
      () => this.endsInTime(),
      Math.min(nextMs, LONGEST_WAIT_MS),
    ).unref()
  }

  homeOf(id: string): string {
    return join(this.folder, id)
  }

  state(machine: Machine): MachineState {
    return stateOf(machine, this.nowMs())
  }

  all(): readonly Machine[] {
    this.clear()
    return this.machines
  }

  running(cloud?: Cloud): readonly Machine[] {
    return this.all().filter(
      (machine) =>
        (cloud === undefined || machine.cloud === cloud) &&
        this.state(machine) !== "gone",
    )
  }

  find(cloud: Cloud, id: string): Machine | undefined {
    return this.running(cloud).find((machine) => machine.id === id)
  }

  make(order: Order, id: string): Machine | "full" {
    const running = this.running()
    const taken = new Set(running.map(({ place }) => place))
    const place = Array.from({ length: PLACES }, (_, at) => at + 1).find(
      (one) => !taken.has(one),
    )
    if (place === undefined || running.length >= (this.settingsNow().most ?? Infinity))
      return "full"
    const madeAtMs = this.nowMs()
    const machine: Machine = {
      ...order,
      id,
      place,
      madeAtMs,
      readyAtMs: madeAtMs + this.settingsNow().startSeconds * 1000,
      stopped: false,
      endsAtMs: order.endsAfterMs === null ? null : madeAtMs + order.endsAfterMs,
    }
    mkdirSync(this.homeOf(id), { recursive: true, mode: 0o700 })
    this.keep([...this.machines, machine])
    return machine
  }

  stop(cloud: Cloud, id: string): boolean {
    if (this.find(cloud, id) === undefined) return false
    const stopsAtMs = this.nowMs() + this.settingsNow().stopSeconds * 1000
    this.keep(
      this.machines.map((machine) =>
        machine.id === id && !machine.stopped
          ? {
              ...machine,
              stopped: true,
              endsAtMs: Math.min(machine.endsAtMs ?? Infinity, stopsAtMs),
            }
          : machine,
      ),
    )
    this.clear()
    return true
  }

  private tagOf(id: string): string {
    return join(this.folder, id)
  }

  async run(id: string, { argv, input, timeMs, keep }: Command): Promise<Ended> {
    const home = this.homeOf(id)
    const [command, ...args] = argv
    const [stdout, stderr] = [keeper(keep), keeper(keep)]
    const child = processes.spawn({
      command,
      args,
      cwd: home,
      env: {
        PATH: process.env.PATH ?? "",
        HOME: home,
        USER: "ubuntu",
        LANG: "C.UTF-8",
        GIT_CEILING_DIRECTORIES: this.folder,
      },
      tag: this.tagOf(id),
      stdin: input,
      onStdout: stdout.take,
      onStderr: stderr.take,
    })
    this.commands.set(child.pid, id)
    let timedOut = false
    let late: NodeJS.Timeout | undefined
    const outOfTime = new Promise<{ readonly code: null }>((done) => {
      late = setTimeout(() => {
        timedOut = true
        processes.signalGroup(child.pid, "SIGKILL")
        late = setTimeout(() => done({ code: null }), OUTPUT_ENDS_MS)
      }, timeMs)
    })
    const { code } = await Promise.race([child.exited, outOfTime])
    clearTimeout(late)
    this.commands.delete(child.pid)
    return { code: code ?? 137, stdout: stdout.kept(), stderr: stderr.kept(), timedOut }
  }

  private endsWhatRunsOn(id: string): void {
    for (const [pid, on] of this.commands)
      if (on === id) processes.signalGroup(pid, "SIGKILL")
    for (const { pid } of processes.left({ tag: this.tagOf(id) }))
      processes.signal(pid, "SIGKILL")
  }

  private clear(): void {
    for (const machine of this.machines) {
      const home = this.homeOf(machine.id)
      if (this.state(machine) !== "gone" || !existsSync(home)) continue
      this.endsWhatRunsOn(machine.id)
      rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 })
    }
  }

  endAll(): void {
    clearTimeout(this.nextEnd)
    this.clear()
    for (const { id } of this.running()) this.endsWhatRunsOn(id)
  }
}

export const newId = (bytes: number): string => randomBytes(bytes).toString("hex")
