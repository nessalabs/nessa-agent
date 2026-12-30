type GrantResult = "adopted" | "duplicate" | "stale"

interface CaptureReservation {
  adopt(handle: object): GrantResult
  cancel(): void
  beginRelease(handle: object): void
  acknowledgeStop(handle: object): void
}

type Admission =
  | { readonly kind: "busy" }
  | { readonly kind: "reserved"; readonly reservation: CaptureReservation }

export interface CaptureArbiter {
  tryReserve(): Admission
  stopUnconfirmed(): void
}

type Slot =
  | { readonly reservation: CaptureReservation; readonly phase: "reserved" }
  | {
      readonly reservation: CaptureReservation
      readonly phase: "owned" | "releasing"
      readonly handle: object
    }

export function createCaptureArbiter(
  mayStillBeOn: () => void = () => {},
): CaptureArbiter {
  let slot: Slot | null = null
  return {
    stopUnconfirmed: mayStillBeOn,
    tryReserve() {
      if (slot) return { kind: "busy" }
      const seen = new WeakSet<object>()
      const reservation: CaptureReservation = {
        adopt(handle) {
          if (seen.has(handle)) return "duplicate"
          seen.add(handle)
          if (slot?.reservation !== reservation || slot.phase !== "reserved")
            return "stale"
          slot = { reservation, phase: "owned", handle }
          return "adopted"
        },
        cancel() {
          if (slot?.reservation === reservation && slot.phase === "reserved") slot = null
        },
        beginRelease(handle) {
          if (
            slot?.reservation !== reservation ||
            slot.phase !== "owned" ||
            slot.handle !== handle
          )
            return
          slot = { reservation, phase: "releasing", handle }
        },
        acknowledgeStop(handle) {
          if (
            slot?.reservation === reservation &&
            slot.phase === "releasing" &&
            slot.handle === handle
          )
            slot = null
        },
      }
      slot = { reservation, phase: "reserved" }
      return { kind: "reserved", reservation }
    },
  }
}
