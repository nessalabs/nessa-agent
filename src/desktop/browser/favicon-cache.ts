interface Held {
  readonly icon: string
  readonly fromPrivate: boolean
}

export type KeptFavicons = ReadonlyMap<string, string>

const none: KeptFavicons = new Map()

export class FaviconCache {
  private readonly entries = new Map<string, Held>()
  private readonly listeners = new Set<() => void>()
  private kept = none
  private bytes = 0

  constructor(
    private readonly byteBudget = 128 * 1024,
    private readonly entryLimit = 64,
  ) {}

  readonly subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  peek(url: string): string | null {
    const { origin } = new URL(url)
    return this.entries.get(origin)?.icon ?? this.kept.get(origin) ?? null
  }

  lookup(url: string): string | null {
    const { origin } = new URL(url)
    const held = this.entries.get(origin)
    if (held === undefined) return this.kept.get(origin) ?? null
    this.entries.delete(origin)
    this.entries.set(origin, held)
    return held.icon
  }

  seenInTheOpen(origin: string): string | null {
    const held = this.entries.get(origin)
    return held && !held.fromPrivate ? held.icon : null
  }

  keep(icons: KeptFavicons) {
    this.kept = icons
    this.tell()
  }

  remember(url: string, icon: string | null, fromPrivate = false) {
    const { origin } = new URL(url)
    this.remove(origin)
    const size = icon ? 2 * (origin.length + icon.length) : 0
    if (icon && size <= this.byteBudget) {
      this.entries.set(origin, { icon, fromPrivate })
      this.bytes += size
      while (this.bytes > this.byteBudget || this.entries.size > this.entryLimit) {
        const oldest = this.entries.keys().next()
        if (oldest.done) break
        this.remove(oldest.value)
      }
    }
    this.tell()
  }

  private tell() {
    for (const listener of [...this.listeners]) listener()
  }

  private remove(origin: string) {
    const held = this.entries.get(origin)
    if (held === undefined) return
    this.bytes -= 2 * (origin.length + held.icon.length)
    this.entries.delete(origin)
  }
}

export const browserFavicons = new FaviconCache()
