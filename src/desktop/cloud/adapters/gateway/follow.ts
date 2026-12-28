import type { UsageSource } from "../../application/ports"

export type Follow = UsageSource["follow"]

export const cloudChangesMs = 30_000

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
