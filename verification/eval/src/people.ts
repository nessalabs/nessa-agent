export type Closable = { close(): void }

export class StaleClient extends Error {
  constructor() {
    super("the gateway exited while this client connected")
    this.name = "StaleClient"
  }
}

export class WorldStopping extends Error {
  constructor() {
    super("the world is stopping")
    this.name = "WorldStopping"
  }
}

type Held<C> = { readonly run: number; readonly pending: Promise<C> }

export type PersonClients<C extends Closable> = {
  client(name: string): Promise<C>
  another(name: string): Promise<C>
  gatewayExited(): void
  stop(): void
  drained(): Promise<void>
}

export function personClients<C extends Closable>(
  connect: (name: string, connection: number) => Promise<C>,
): PersonClients<C> {
  let connections = 0
  let run = 0
  let stopping = false
  const held = new Map<string, Held<C>>()
  const open = new Set<C>()
  const inFlight = new Set<Promise<unknown>>()

  const closeOpen = () => {
    for (const client of open) client.close()
    open.clear()
    held.clear()
  }

  const opening = (name: string): Held<C> => {
    const started = run
    const pending = connect(name, (connections += 1)).then(
      (client) => {
        if (stopping || started !== run) {
          client.close()
          throw stopping ? new WorldStopping() : new StaleClient()
        }
        open.add(client)
        return client
      },
      (error: unknown) => {
        if (stopping) throw new WorldStopping()
        if (started !== run) throw new StaleClient()
        throw error
      },
    )
    const settled = pending.then(
      () => {},
      () => {},
    )
    inFlight.add(settled)
    void settled.finally(() => inFlight.delete(settled))
    return { run: started, pending }
  }

  const start = (name: string): Held<C> => {
    const entry = opening(name)
    held.set(name, entry)
    return entry
  }

  return {
    async client(name) {
      for (;;) {
        if (stopping) throw new WorldStopping()
        const current = held.get(name)
        const entry = current !== undefined && current.run === run ? current : start(name)
        try {
          return await entry.pending
        } catch (error) {
          if (held.get(name) === entry) held.delete(name)
          if (error instanceof StaleClient) continue
          throw error
        }
      }
    },
    async another(name) {
      for (;;) {
        if (stopping) throw new WorldStopping()
        try {
          return await opening(name).pending
        } catch (error) {
          if (error instanceof StaleClient) continue
          throw error
        }
      }
    },
    gatewayExited() {
      run += 1
      closeOpen()
    },
    stop() {
      stopping = true
      closeOpen()
    },
    async drained() {
      while (inFlight.size > 0) await Promise.all([...inFlight])
    },
  }
}
