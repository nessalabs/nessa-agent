import type { ConnectedClient, NessaConnectionClosedError } from "@nessa/client"
import { link, standalone, type Link, type LinkEvent } from "./link.js"

/** What the dashboard needs of a connected client. */
export type DashboardClient = Pick<
  ConnectedClient,
  "connection" | "sessions" | "close" | "onClose"
>

/** What the dashboard shows: its own count, and Nessa's when linked. */
export interface Summary {
  readonly link: Link["phase"]
  readonly tasks: number
  readonly nessa?: { readonly healthy: boolean; readonly chats?: number }
  readonly why?: string
}

export function revokedError(error: unknown): boolean {
  if (typeof error !== "object" || error === null) return false
  const { closeReason, cause } = error as Partial<NessaConnectionClosedError>
  return closeReason === "credential_revoked" || revokedError(cause)
}

const healthy = (health: unknown) =>
  typeof health === "object" && health !== null && "ok" in health && health.ok === true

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
    if (!this.#send({ type: "connect" }).open) return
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
    const off = client.onClose((error) => {
      if (this.#client !== client) return
      if (revokedError(error)) this.#revoked()
      else this.disconnect()
    })
    if (this.#client === client) this.#off = off
    else off()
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
      const health = await client.connection.getGatewayHealth()
      const chats = await client.sessions.list().then(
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
        nessa: { healthy: healthy(health), ...(chats === undefined ? {} : { chats }) },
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
