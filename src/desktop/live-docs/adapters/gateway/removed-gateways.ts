interface Registered {
  readonly gatewayId: string
}

export function removedGateways(registry: {
  list(): readonly Registered[]
  subscribe(listener: (gateways: readonly Registered[]) => void): () => void
}): (listener: (name: string) => void) => void {
  return (listener) => {
    let known = registry.list().map(({ gatewayId }) => gatewayId)
    registry.subscribe((gateways) => {
      const now = gateways.map(({ gatewayId }) => gatewayId)
      const gone = known.filter((name) => !now.includes(name))
      known = now
      gone.forEach(listener)
    })
  }
}
