import { expect, it } from "vitest"
import { createCaptureArbiter } from "./capture-lease"

function reserve(arbiter: ReturnType<typeof createCaptureArbiter>) {
  const admission = arbiter.tryReserve()
  if (admission.kind !== "reserved") throw new Error("Expected a free capture slot")
  return admission.reservation
}

it("keeps the slot busy until the adopted handle is exactly acknowledged in release", () => {
  const capture = createCaptureArbiter()
  const reservation = reserve(capture)
  const handle = {}
  const other = {}
  expect(capture.tryReserve()).toEqual({ kind: "busy" })
  expect(reservation.adopt(handle)).toBe("adopted")
  expect(reservation.adopt(handle)).toBe("duplicate")
  expect(reservation.adopt(other)).toBe("stale")
  reservation.beginRelease(other)
  reservation.cancel()
  reservation.acknowledgeStop(handle)
  expect(capture.tryReserve()).toEqual({ kind: "busy" })
  reservation.beginRelease(handle)
  reservation.beginRelease(handle)
  expect(reservation.adopt(handle)).toBe("duplicate")
  reservation.acknowledgeStop(other)
  expect(capture.tryReserve()).toEqual({ kind: "busy" })
  reservation.acknowledgeStop(handle)
  const next = reserve(capture)
  expect(next.adopt(other)).toBe("adopted")
  next.beginRelease(other)
  reservation.acknowledgeStop(handle)
  reservation.acknowledgeStop(other)
  expect(reservation.adopt(handle)).toBe("duplicate")
  expect(capture.tryReserve()).toEqual({ kind: "busy" })
  next.acknowledgeStop(other)
  expect(capture.tryReserve().kind).toBe("reserved")
})

it("cancels a reservation without admitting its late grant or retiring its successor", () => {
  const capture = createCaptureArbiter()
  const retired = reserve(capture)
  retired.cancel()
  const current = reserve(capture)
  retired.cancel()
  const late = {}
  expect(retired.adopt(late)).toBe("stale")
  expect(retired.adopt(late)).toBe("duplicate")
  expect(capture.tryReserve()).toEqual({ kind: "busy" })
  expect(current.adopt({})).toBe("adopted")
  expect(createCaptureArbiter().tryReserve().kind).toBe("reserved")
})
