import type { UsageSource } from "../../application/ports"

export type Follow = UsageSource["follow"]

export const cloudChangesMs = 30_000
export const cloudDevicesMs = 300_000

export interface Announcement {
  readonly tell: () => void
  readonly follow: Follow
}

export function announcement(): Announcement {
  const heard = new Set<() => void>()
  return {
    tell: () => [...heard].forEach((changed) => changed()),
    follow: (changed) => {
      const hear = () => changed()
      heard.add(hear)
      return () => heard.delete(hear)
    },
  }
}

export function windowReturns(
  host: Pick<Window, "addEventListener" | "removeEventListener">,
): Follow {
  return (changed) => {
    host.addEventListener("focus", changed)
    return () => host.removeEventListener("focus", changed)
  }
}

export function everySoOften(
  after: (ms: number, run: () => void) => () => void,
  ms: number,
): Follow {
  return (changed) => {
    let stop: () => void
    const wait = () => {
      stop = after(ms, () => {
        wait()
        changed()
      })
    }
    wait()
    return () => stop()
  }
}

export function pageShown(
  page: Pick<Document, "addEventListener" | "removeEventListener" | "visibilityState">,
): Follow {
  return (changed) => {
    const look = () => {
      if (page.visibilityState === "visible") changed()
    }
    page.addEventListener("visibilitychange", look)
    return () => page.removeEventListener("visibilitychange", look)
  }
}
