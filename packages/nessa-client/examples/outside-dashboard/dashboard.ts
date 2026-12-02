import {
  type NessaConnectionClosedError,
  type ConnectionState,
  type HealthResult,
  type NessaClient,
} from "@nessa/client"
import { link, standalone, type Link, type LinkEvent } from "./link.js"

/** What the dashboard needs of a connected client. */
export type DashboardClient = Pick<NessaClient, "server" | "conversation" | "close"> & {
  readonly connectionState: ConnectionState
  onConnectionStateChange(listener: (state: ConnectionState) => void): () => void
}

/** What the dashboard shows: its own count, and Nessa's when linked. */
export interface Summary {
  readonly link: Link["phase"]
  readonly tasks: number
  readonly nessa?: { readonly healthy: boolean; readonly chats?: number }
  readonly why?: string
}

/** Read by its close reason, so a second copy of the client in a bundle still counts. */
export function revokedError(error: unknown): boolean {
  const reason: NessaConnectionClosedError["closeReason"] | undefined =
    typeof error === "object" && error !== null && "closeReason" in error
      ? (error as NessaConnectionClosedError).closeReason
      : undefined
  return reason === "credential_revoked"
}

/**
 * A small program that works on its own and, given a key, also shows what
 * Nessa says. It holds at most one client: the one its current link opened.
 */
export class Dashboard {
  #link: Link = standalone
  #client?: DashboardClient
  #off = () => {}

  constructor(
    private readonly open: (key: string) => Promise<DashboardClient>,
    private readonly tasks: () => number,
  ) {}

  get link(): Link {
    return this.#link
  }

  async connect(key: string): Promise<void> {
    this.#send({ type: "connect" })
    if (this.#link.phase !== "connecting") return
    const version = this.#link.version
    let client: DashboardClient
    try {
      client = await this.open(key)
    } catch (error) {
      this.#send({ type: "failed", version, revoked: revokedError(error) })
      return
    }
    const { close } = this.#send({ type: "opened", version })
    if (close) {
      client.close()
      return
    }
    this.#client = client
    this.#off = client.onConnectionStateChange((state) => {
      if (state.status === "closed" && revokedError(state.error)) this.#revoked()
    })
  }

  disconnect(): void {
    this.#send({ type: "disconnect" })
    this.#drop()
  }

  async summary(): Promise<Summary> {
    const tasks = this.tasks()
    const client = this.#client
    if (this.#link.phase !== "connected" || !client) return this.#unlinked(tasks)
    const version = this.#link.version
    try {
      const health: HealthResult = await client.server.health()
      const chats = await client.conversation.list().then(
        (listed) => listed.conversations.length,
        (error: unknown) => {
          if (revokedError(error)) throw error
          return undefined
        },
      )
      if (this.#link.version !== version || this.#link.phase !== "connected")
        return this.#unlinked(tasks)
      return {
        link: "connected",
        tasks,
        nessa: { healthy: health.ok, ...(chats === undefined ? {} : { chats }) },
      }
    } catch (error) {
      if (revokedError(error) && this.#link.version === version) this.#revoked()
      return this.#unlinked(tasks)
    }
  }

  #unlinked(tasks: number): Summary {
    const current = this.#link
    return {
      link: current.phase,
      tasks,
      ...(current.phase === "stopped" ? { why: current.why } : {}),
    }
  }

  #revoked(): void {
    this.#send({ type: "revoked" })
    this.#drop()
  }

  #drop(): void {
    this.#off()
    this.#off = () => {}
    this.#client?.close()
    this.#client = undefined
  }

  #send(event: LinkEvent) {
    const next = link(this.#link, event)
    this.#link = next.link
    return next
  }
}
