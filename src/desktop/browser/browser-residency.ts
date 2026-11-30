// A live desktop page pays for a native webview. Blank and parked tabs only
// retain their React host. Map insertion order records when a view went idle.
export class BrowserResidency {
  private readonly live = new Set<() => void>()
  private readonly idle = new Map<() => void, ReturnType<typeof setTimeout>>()

  constructor(
    private readonly budget = 10,
    private readonly idleMs = 5 * 60_000,
  ) {}

  attach(park: () => void, visible = true) {
    this.live.add(park)
    if (visible) this.trim()
    else this.visibility(park, false)
  }

  visibility(park: () => void, visible: boolean) {
    if (!this.live.has(park)) return
    if (visible) this.cancelTimer(park)
    else if (!this.idle.has(park)) {
      this.idle.set(
        park,
        setTimeout(() => this.park(park), this.idleMs),
      )
      this.trim()
    }
  }

  release(park: () => void) {
    this.cancelTimer(park)
    this.live.delete(park)
  }

  private trim() {
    while (this.live.size > this.budget) {
      const oldest = this.idle.keys().next()
      if (oldest.done) return
      this.park(oldest.value)
    }
  }

  private park(callback: () => void) {
    this.release(callback)
    callback()
  }

  private cancelTimer(park: () => void) {
    const timer = this.idle.get(park)
    if (timer !== undefined) clearTimeout(timer)
    this.idle.delete(park)
  }
}
