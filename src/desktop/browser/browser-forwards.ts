/** A tab holds each visited cloud port until it closes, including while parked.
 * Keeping earlier leases lets browser history and external windows revisit them. */
export interface BrowserForwardSource {
  acquire(
    port: number,
  ): Promise<{ localPort: number; closed: Promise<void>; release(): void }>
}

export function isLoopback(address: string): boolean {
  return (
    URL.canParse(address) &&
    ["localhost", "127.0.0.1", "[::1]"].includes(new URL(address).hostname)
  )
}

export class BrowserForwards {
  private readonly ports = new Map<number, Promise<number>>()
  private readonly remotePorts = new Map<number, { port: number; live: boolean }>()
  private readonly releases = new Set<() => void>()
  private closed = false

  constructor(
    private readonly source: BrowserForwardSource,
    private readonly onDisconnect?: (localPort: number) => void,
  ) {}

  async resolve(address: string): Promise<string> {
    if (this.closed) throw Error("Browser tab closed")
    const url = new URL(address)
    if (!isLoopback(address)) return address
    if (url.protocol !== "http:") throw Error("Cloud port previews require HTTP")
    const entered = Number(url.port || 80)
    const port =
      url.hostname === "127.0.0.1"
        ? (this.remotePorts.get(entered)?.port ?? entered)
        : entered
    let pending = this.ports.get(port)
    if (!pending) {
      pending = this.source
        .acquire(port)
        .then((lease) => {
          if (this.closed) {
            lease.release()
            throw Error("Browser tab closed")
          }
          this.releases.add(lease.release)
          const binding = { port, live: true }
          this.remotePorts.set(lease.localPort, binding)
          void lease.closed.then(() => {
            if (this.ports.get(port) === pending) this.ports.delete(port)
            const current = this.remotePorts.get(lease.localPort) === binding
            if (current) this.remotePorts.set(lease.localPort, { port, live: false })
            this.releases.delete(lease.release)
            lease.release()
            if (current && !this.closed) this.onDisconnect?.(lease.localPort)
          })
          return lease.localPort
        })
        .catch((error) => {
          this.ports.delete(port)
          throw error
        })
      this.ports.set(port, pending)
    }
    url.hostname = "127.0.0.1"
    url.port = String(await pending)
    return url.href
  }

  cloudAddress(address: string): string | null {
    if (!isLoopback(address)) return null
    const url = new URL(address)
    const binding = this.remotePorts.get(Number(url.port || 80))
    if (url.hostname !== "127.0.0.1" || !binding) return url.href
    url.hostname = "localhost"
    url.port = String(binding.port)
    return url.href
  }

  isDisconnected(address: string) {
    const url = new URL(address)
    const port = Number(url.port || 80)
    return url.hostname === "127.0.0.1" && this.remotePorts.get(port)?.live === false
  }

  close() {
    this.closed = true
    for (const release of this.releases) release()
    this.releases.clear()
  }
}
