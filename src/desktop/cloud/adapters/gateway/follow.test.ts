import { expect, it, vi } from "vitest"
import { everySoOften } from "./follow"

it("[CLOUDUI-012|test|follows] asks again after every wait and stops when it is let go", () => {
  const waits: { run: () => void; stop: () => void }[] = []
  const after = (_ms: number, run: () => void) => {
    const stop = vi.fn()
    waits.push({ run, stop })
    return stop
  }
  const changed = vi.fn()
  const stop = everySoOften(after, 30)(changed)
  waits[0]?.run()
  waits[1]?.run()
  expect(changed).toHaveBeenCalledTimes(2)
  stop()
  expect(waits[2]?.stop).toHaveBeenCalledOnce()
})
