/** A tab holds each visited cloud port until it closes, including while parked.
 * Keeping earlier leases lets browser history and external windows revisit them. */
export interface BrowserForwardSource {
  acquire(
    port: number,
  ): Promise<{ localPort: number; closed: Promise<void>; release(): void }>
}

export class BrowserForwards {
  private readonly ports = new Map<number, Promise<number>>()
  private readonly remotePorts = new Map<number, number>()
  private readonly releases = new Set<() => void>()
  private closed = false

  constructor(
    private readonly source: BrowserForwardSource,
    private readonly onDisconnect?: (localPort: number) => void,
  ) {}

  async resolve(address: string): Promise<string> {
    if (this.closed) throw Error("Browser tab closed")
    const url = new URL(address)
    if (!["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)) return address
    if (url.protocol !== "http:") throw Error("Cloud port previews require HTTP")
    const entered = Number(url.port || 80)
    const port =
      url.hostname === "127.0.0.1" ? (this.remotePorts.get(entered) ?? entered) : entered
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
          this.remotePorts.set(lease.localPort, port)
          void lease.closed.then(() => {
            if (this.ports.get(port) === pending) this.ports.delete(port)
            this.releases.delete(lease.release)
            lease.release()
            if (!this.closed) this.onDisconnect?.(lease.localPort)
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

  close() {
    this.closed = true
    for (const release of this.releases) release()
    this.releases.clear()
  }
}
