import { NessaConnectionClosedError } from "../connection-closed-error.js"
import type { Connection, Link, Peer, SendNews, Sent } from "../connection.js"
import { NessaRpcError } from "../rpc-error.js"

export type FakeSend = {
  readonly method: string
  readonly params: unknown
  readonly runId: string
  readonly peer: Peer
  readonly hear: (news: SendNews) => void
  forgotten: boolean
}

export const home: Peer = {
  gatewayId: "gateway",
  organizationId: "organization",
  principalId: "person",
}

export class FakeConnection implements Connection {
  readonly sends: FakeSend[] = []
  readonly watchers = new Set<() => void>()
  nextSend: SendNews | Error | undefined
  during = () => {}
  private peer: Peer | "not_connected" | "closed"

  constructor(peer: Peer | "not_connected" | "closed" = home) {
    this.peer = peer
  }

  look(): Link {
    if (typeof this.peer === "string") return { status: this.peer }
    const peer = this.peer
    return {
      status: "connected",
      peer,
      sender: {
        send: (method, params, hear): Sent => {
          const instead = this.nextSend
          this.nextSend = undefined
          if (instead instanceof Error) throw instead
          const send: FakeSend = {
            method,
            params,
            peer,
            hear,
            runId: `run-${this.sends.length + 1}`,
            forgotten: false,
          }
          this.sends.push(send)
          this.during()
          if (instead) hear(instead)
          return {
            runId: send.runId,
            forget: () => {
              send.forgotten = true
            },
          }
        },
      },
    }
  }

  onChange(handler: () => void): () => void {
    const watcher = () => handler()
    this.watchers.add(watcher)
    return () => {
      this.watchers.delete(watcher)
    }
  }

  become(peer: Peer | "not_connected" | "closed"): void {
    this.peer = peer
    for (const watcher of [...this.watchers]) watcher()
  }

  answer(payload: unknown, send = this.sends.length): void {
    this.sends[send - 1].hear({ type: "answered", payload })
  }

  refuse(
    code: string,
    facts: { applied?: "no" | "unknown"; details?: unknown } = {},
    send = this.sends.length,
  ): void {
    const { runId, hear } = this.sends[send - 1]
    hear({
      type: "refused",
      error: new NessaRpcError(
        code,
        `refused: ${code}`,
        facts.details,
        runId,
        facts.applied,
      ),
    })
  }

  lose(send = this.sends.length): void {
    this.sends[send - 1].hear({
      type: "lost",
      error: new NessaConnectionClosedError(1006, ""),
    })
  }
}
