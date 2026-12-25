export type Standing = "here" | "gone" | "unknown"

export interface Standings {
  standing(name: string): Standing
  onStandings(listener: () => void): void
}

interface Registered {
  readonly gatewayId: string
  readonly sshHost?: unknown
}

export function gatewayStandings({
  local,
  registry,
  sshHosts,
}: {
  local: string
  registry: {
    list(): readonly Registered[]
    subscribe(listener: (gateways: readonly Registered[]) => void): () => void
  }
  sshHosts?: {
    registered(): readonly string[] | undefined
    subscribe(listener: () => void): () => void
  }
}): Standings {
  const removed = new Set<string>()
  let listed: readonly Registered[] = registry.list()
  registry.subscribe((gateways) => {
    const now = new Set(gateways.map(({ gatewayId }) => gatewayId))
    for (const { gatewayId, sshHost } of listed)
      if (sshHost === undefined && !now.has(gatewayId)) removed.add(gatewayId)
    now.forEach((name) => removed.delete(name))
    listed = gateways
  })

  return {
    standing: (name) => {
      if (name === local || listed.some(({ gatewayId }) => gatewayId === name))
        return "here"
      if (removed.has(name)) return "gone"
      const registered = sshHosts?.registered()
      return registered === undefined || registered.includes(name) ? "unknown" : "gone"
    },
    onStandings: (listener) => {
      registry.subscribe(() => listener())
      sshHosts?.subscribe(() => listener())
    },
  }
}
