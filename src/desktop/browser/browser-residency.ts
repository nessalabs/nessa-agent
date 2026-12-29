import type { PageMemory } from "../../host/window"

export interface PageUse {
  readonly memory: PageMemory | null
  readonly audible: boolean
}

export type Farewell = () => Promise<() => void>

export class BrowserResidency {
  private readonly shown = new Set<() => void>()
  private readonly hidden = new Set<() => void>()
  private readonly uses = new Map<() => void, PageUse>()
  private readonly farewells = new Map<() => void, Farewell>()
  private leaving: { readonly park: () => void } | null = null
  private trimming = false

  constructor(private readonly unmeasured = 10) {}

  attach(park: () => void, visible = true, farewell?: Farewell) {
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
    if (this.leaving?.park !== park) return
    this.leaving = null
    this.settle()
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
    if (this.leaving) return
    for (let oldest = this.oldestOver(); oldest; oldest = this.oldestOver()) {
      const farewell = this.farewells.get(oldest)
      if (!farewell) {
        this.letGo(oldest)
        continue
      }
      const attempt = { park: oldest }
      this.leaving = attempt
      void farewell().then(
        (gone) => this.finish(attempt, gone),
        () => this.finish(attempt),
      )
      return
    }
  }

  private finish(attempt: { readonly park: () => void }, gone?: () => void) {
    if (this.leaving !== attempt) return
    this.leaving = null
    const { park } = attempt
    if (this.oldestOver() === park) {
      gone?.()
      this.letGo(park)
    }
    this.settle()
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
    for (const park of this.hidden) {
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
    for (const park of this.hidden) if (stays(park)) held.add(processOf(park))
    const used = [...kept.values()].reduce((sum, each) => sum + each, 0)
    return [
      ...(used > room ? measured.filter((park) => !held.has(processOf(park))) : []),
      ...(unmeasured.length > this.unmeasured ? unmeasured : []),
    ].find((park) => !stays(park))
  }
}
