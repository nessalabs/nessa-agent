export type DrawAnswer = "drawn" | "stopped" | "full" | "refused"

export type PageHost = {
  readonly draw: (mount: number, name: string) => Promise<DrawAnswer>
  readonly gone: (mount: number) => void
  readonly tryAgain: (name: string) => void
}

export type PageStanding =
  | { readonly kind: "closed" | "opening" | "stopped" | "full" | "refused" }
  | { readonly kind: "shown"; readonly mount: number }

type Live = {
  readonly name: string
  readonly mount: number
  phase: "asking" | "drawn" | "leaving"
}

export type LivePage = {
  readonly subscribe: (listener: () => void) => () => void
  readonly standing: (name: string) => PageStanding
  readonly open: (name: string) => void
  readonly offer: (name: string) => void
  readonly close: (name: string) => void
  readonly tryAgain: (name: string) => void
  readonly left: (mount: number) => void
  readonly away: (name: string) => void
  readonly full: (mount: number) => void
}

const closed: PageStanding = { kind: "closed" }
const opening: PageStanding = { kind: "opening" }
const stoppedPage: PageStanding = { kind: "stopped" }
const refusedPage: PageStanding = { kind: "refused" }
const fullPage: PageStanding = { kind: "full" }

const alwaysDrawn: PageHost = {
  draw: () => Promise.resolve("drawn"),
  gone: () => undefined,
  tryAgain: () => undefined,
}

export function createLivePage(
  host: PageHost = alwaysDrawn,
  stoppedBefore: Iterable<string> = [],
): LivePage {
  const stopped = new Set(stoppedBefore)
  const refused = new Map<string, PageStanding>()
  const offered = new Set<string>()
  const listeners = new Set<() => void>()
  let mounts = 0
  let live: Live | undefined
  let shown: PageStanding = closed
  let wanted: string | undefined
  let resting: string | undefined

  const settle = () => {
    if (live?.phase === "drawn" && live.name !== wanted) live.phase = "leaving"
    if (!live && wanted !== undefined) ask(wanted)
    shown = live?.phase === "drawn" ? { kind: "shown", mount: live.mount } : closed
    listeners.forEach((listener) => listener())
  }
  const ask = (name: string) => {
    const asked: Live = { name, mount: ++mounts, phase: "asking" }
    live = asked
    host.draw(asked.mount, name).then(
      (answer) => answered(asked, answer),
      () => answered(asked, "refused"),
    )
  }
  const answered = (asked: Live, answer: DrawAnswer) => {
    if (answer === "drawn" && wanted === asked.name) asked.phase = "drawn"
    else {
      live = undefined
      if (answer === "drawn") host.gone(asked.mount)
      else {
        if (answer === "stopped") stopped.add(asked.name)
        else refused.set(asked.name, answer === "full" ? fullPage : refusedPage)
        if (wanted === asked.name) wanted = undefined
      }
    }
    settle()
  }

  const open = (name: string) => {
    if (stopped.has(name) || refused.has(name) || wanted === name) return
    wanted = name
    resting = undefined
    settle()
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    standing: (name) => {
      if (stopped.has(name)) return stoppedPage
      const why = refused.get(name)
      if (why) return why
      if (live?.name === name && live.phase === "drawn") return shown
      return wanted === name ? opening : closed
    },
    open,
    offer: (name) => {
      const returns = resting === name && wanted === undefined
      if (offered.has(name) && !returns) return
      offered.add(name)
      open(name)
    },
    close: (name) => {
      if (wanted !== name) return
      wanted = undefined
      settle()
    },
    tryAgain: (name) => {
      if (stopped.delete(name)) host.tryAgain(name)
      refused.delete(name)
      wanted = name
      settle()
    },
    left: (mount) => {
      if (live?.mount !== mount || live.phase === "asking") return
      if (live.phase === "drawn") {
        wanted = undefined
        resting = live.name
      }
      live = undefined
      host.gone(mount)
      settle()
    },
    full: (mount) => {
      if (live?.mount !== mount) return
      refused.set(live.name, fullPage)
      if (wanted === live.name) wanted = undefined
      settle()
    },
    away: (name) => {
      if (wanted !== name || live?.phase === "drawn") return
      wanted = undefined
      resting = name
      settle()
    },
  }
}
