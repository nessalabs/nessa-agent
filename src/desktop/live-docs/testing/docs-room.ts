import {
  CallFailed,
  DocEndReason,
  DocErrorCode,
  DocPersonKind,
  NessaRpcError,
  Refusal,
  type DocsListener,
} from "@nessa/client/internal"
import type { GatewayDocs } from "../adapters/gateway/gateway-docs"

interface Desk {
  readonly liveId: string
  readonly writer: number
  readonly name: string
  readonly listener: () => DocsListener | undefined
  read: boolean
  readonly waiting: (() => void)[]
}

export const refused = (code: string) =>
  new Refusal("doc", code, "no", {
    message: code,
    listed: true,
    cause: new NessaRpcError(code, code),
  })
export const unanswered = () => new CallFailed("doc", "lost", "unknown")

export type Fault = "refuse" | "lose_answer" | "fail"

export class DocsRoom {
  readonly log: number[] = []
  readonly calls: string[] = []
  desks: Desk[] = []
  gone: DocErrorCode | "busy" | undefined
  canWrite = true
  readonly versions: string[] = []
  private writers = 0
  private faults: { method: string; fault: Fault; code: string }[] = []

  next(method: string, fault: Fault, code: string = "busy") {
    this.faults.push({ method, fault, code })
  }

  add(byte: number, except?: Desk): number {
    const seq = this.log.push(byte)
    const change = { seq, data: Uint8Array.of(byte), more: false, by: who("Tom") }
    for (const desk of this.desks) {
      if (desk !== except) {
        this.tell(desk, (to) => to.changed({ ...change, liveId: desk.liveId }))
      }
    }
    return seq
  }

  unreadable() {
    for (const desk of this.desks) desk.listener()?.unreadable()
  }

  end(reason: DocEndReason) {
    const ended = this.desks
    this.desks = []
    for (const desk of ended) desk.listener()?.ended(desk.liveId, reason)
  }

  client(name: string): GatewayDocs {
    let listener: DocsListener | undefined
    const find = (liveId: string) => {
      const desk = this.desks.find((one) => one.liveId === liveId)
      if (desk === undefined) throw refused(DocErrorCode.LiveEnded)
      return desk
    }
    return {
      join: (_, have) =>
        this.call("join", async () => {
          if (this.gone !== undefined) throw refused(this.gone)
          this.calls.push(have === undefined ? "join" : `join having ${[...have]}`)
          const writer = (this.writers += 1)
          const desk: Desk = {
            liveId: `live-${writer}`,
            writer,
            name,
            listener: () => listener,
            read: false,
            waiting: [],
          }
          const others = this.desks
          this.desks = [...others, desk]
          for (const other of others) {
            this.tell(desk, (to) => to.presence(here(desk, other)))
            this.tell(other, (to) => to.presence(here(other, desk)))
          }
          const { liveId } = desk
          return {
            liveId,
            writer,
            canWrite: this.canWrite,
            head: this.log.length,
            parts: 1,
          }
        }),
      state: ({ liveId, head }) =>
        this.call("state", async () => {
          const desk = find(liveId)
          desk.read = true
          queueMicrotask(() => desk.waiting.splice(0).forEach((tell) => tell()))
          return Uint8Array.from(this.log.slice(0, head))
        }),
      change: (liveId, update) =>
        this.call("change", async () => {
          const desk = find(liveId)
          this.calls.push(`change ${[...update]}`)
          const fresh = [...update].filter((byte) => !this.log.includes(byte))
          return fresh.map((byte) => this.add(byte, desk)).at(-1)
        }),
      presence: (liveId, at) =>
        this.call("presence", async () => {
          const desk = find(liveId)
          this.calls.push(`presence ${at === null ? "none" : [...at]}`)
          for (const other of this.desks) {
            if (other === desk) continue
            const caret = at === null ? {} : { at }
            this.tell(other, (to) => to.presence({ ...here(other, desk), ...caret }))
          }
        }),
      saveVersion: (liveId) =>
        this.call("saveVersion", async () => {
          find(liveId)
          if (!this.canWrite) throw refused(DocErrorCode.ReadOnly)
          return this.versions.push(this.log.join())
        }),
      leave: (liveId) =>
        this.call("leave", async () => {
          this.calls.push(`leave ${liveId}`)
          const desk = this.desks.find((one) => one.liveId === liveId)
          if (desk === undefined) return
          this.desks = this.desks.filter((one) => one !== desk)
          for (const other of this.desks) {
            this.tell(other, (to) => to.presence({ ...here(other, desk), here: false }))
          }
        }),
      keep: (_, numbers) =>
        this.call("keep", async () => {
          this.calls.push("keep")
          if (this.gone !== undefined) throw refused(this.gone)
          const writers = Array.from({ length: numbers }, () => (this.writers += 1))
          return { canWrite: this.canWrite, writers: this.canWrite ? writers : [] }
        }),
      personKey: () => this.call("personKey", async () => new TextEncoder().encode(name)),
      follow: (next) => {
        listener = next
        return () => {
          if (listener === next) listener = undefined
        }
      },
    }
  }

  private tell(desk: Desk, say: (to: DocsListener) => void) {
    const tell = () => {
      const to = desk.listener()
      if (to !== undefined) say(to)
    }
    if (desk.read) tell()
    else desk.waiting.push(tell)
  }

  private async call<T>(method: string, run: () => Promise<T>): Promise<T> {
    const at = this.faults.findIndex((one) => one.method === method)
    const [met] = at < 0 ? [] : this.faults.splice(at, 1)
    await Promise.resolve()
    if (met?.fault === "refuse") throw refused(met.code)
    if (met?.fault === "fail") throw unanswered()
    const answer = await run()
    if (met?.fault === "lose_answer") throw unanswered()
    return answer
  }
}

const who = (name: string) => ({ kind: DocPersonKind.Person, name, person: name })

const here = (to: Desk, one: Desk) => ({
  liveId: to.liveId,
  writer: one.writer,
  by: who(one.name),
  here: true,
})
