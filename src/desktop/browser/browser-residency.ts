import type { PageMemory } from "../../host/window"

export interface PageUse {
  readonly memory: PageMemory | null
  readonly audible: boolean
}

export class BrowserResidency {
  private readonly shown = new Set<() => void>()
  private readonly hidden = new Set<() => void>()
  private readonly uses = new Map<() => void, PageUse>()
  private readonly farewells = new Map<() => void, () => Promise<void>>()
  private readonly leaving = new Set<() => void>()
  private trimming = false

  constructor(private readonly unmeasured = 10) {}

  attach(park: () => void, visible = true, farewell?: () => Promise<void>) {
    this.shown.add(park)
    if (farewell) this.farewells.set(park, farewell)
    if (!visible) this.visibility(park, false)
  }

  visibility(park: () => void, visible: boolean) {
    const from = visible ? this.hidden : this.shown
    if (!from.delete(park)) return
    if (visible) this.shown.add(park)
    else {
      this.hidden.add(park)
      this.settle()
    }
  }

  weigh(park: () => void, use: PageUse) {
    if (!this.shown.has(park) && !this.hidden.has(park)) return
    this.uses.set(park, use)
    this.settle()
  }

  release(park: () => void) {
    this.shown.delete(park)
    this.hidden.delete(park)
    this.uses.delete(park)
    this.farewells.delete(park)
    this.leaving.delete(park)
  }

  private settle() {
    if (this.trimming) return
    this.trimming = true
    queueMicrotask(() => {
      this.trimming = false
      this.trim()
    })
  }

  private trim() {
    for (let oldest = this.oldestOver(); oldest; oldest = this.oldestOver()) {
      const farewell = this.farewells.get(oldest)
      if (farewell) {
        this.leaving.add(oldest)
        const said = () => this.finish(oldest)
        void farewell().then(said, said)
      } else this.letGo(oldest)
    }
  }

  private finish(park: () => void) {
    if (!this.leaving.delete(park)) return
    if (this.oldestOver() === park) this.letGo(park)
    else this.settle()
  }

  private letGo(park: () => void) {
    this.release(park)
    park()
  }

  private oldestOver(): (() => void) | undefined {
    const processOf = (park: () => void) => this.uses.get(park)?.memory?.process
    const held = new Set([...this.shown].map(processOf))
    const kept = new Map<number, number>()
    const measured: (() => void)[] = []
    const unmeasured: (() => void)[] = []
    let room = Infinity
    const staying = [...this.hidden].filter((park) => !this.leaving.has(park))
    for (const park of staying) {
      const memory = this.uses.get(park)?.memory
      if (!memory) unmeasured.push(park)
      else if (!held.has(memory.process)) {
        measured.push(park)
        kept.set(memory.process, memory.used)
        room = memory.room
      }
    }
    const last = [...this.hidden].at(-1)
    const stays = (park: () => void) =>
      park === last || this.uses.get(park)?.audible === true
    for (const park of staying) if (stays(park)) held.add(processOf(park))
    const used = [...kept.values()].reduce((sum, each) => sum + each, 0)
    return [
      ...(used > room ? measured.filter((park) => !held.has(processOf(park))) : []),
      ...(unmeasured.length > this.unmeasured ? unmeasured : []),
    ].find((park) => !stays(park))
  }
}
