/** Per-window LRU of 32px PNGs. Charge two bytes per string code unit for
 * both key and value. The entry cap also bounds Map bookkeeping overhead. */
export class FaviconCache {
  private readonly entries = new Map<string, string>()
  private bytes = 0

  constructor(
    private readonly byteBudget = 128 * 1024,
    private readonly entryLimit = 64,
  ) {}

  /** Painting a background tab does not count as revisiting its site. */
  peek(url: string): string | null {
    return this.entries.get(new URL(url).origin) ?? null
  }

  lookup(url: string): string | null {
    const origin = new URL(url).origin
    const value = this.entries.get(origin)
    if (value === undefined) return null
    this.entries.delete(origin)
    this.entries.set(origin, value)
    return value
  }

  remember(url: string, png: string | null) {
    const origin = new URL(url).origin
    this.remove(origin)
    if (!png) return
    const size = 2 * (origin.length + png.length)
    if (size > this.byteBudget) return
    this.entries.set(origin, png)
    this.bytes += size
    while (this.bytes > this.byteBudget || this.entries.size > this.entryLimit) {
      const oldest = this.entries.keys().next()
      if (oldest.done) break
      this.remove(oldest.value)
    }
  }

  private remove(origin: string) {
    const value = this.entries.get(origin)
    if (value === undefined) return
    this.bytes -= 2 * (origin.length + value.length)
    this.entries.delete(origin)
  }
}

export const browserFavicons = new FaviconCache()
