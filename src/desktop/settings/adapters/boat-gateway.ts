import {
  BoatErrorCode,
  refusalCode,
  type BoatStatus,
  type ClientGroups,
} from "@nessa/client/internal"
import { BOAT_POLL_MS } from "./gateway-defaults"
export interface BoatGateway {
  read(): Promise<BoatStatus>
  signIn(): Promise<BoatStatus>
  cancelSignIn(): Promise<BoatStatus>
  disconnect(): Promise<BoatStatus>
  open(url: string): void
  readonly pollMs: number
}
export function boatSignInUnavailable(cause: unknown): boolean {
  return refusalCode(cause) === BoatErrorCode.BoatSignInUnavailable
}

export function boatGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
  open: (url: string) => void,
  pollMs = BOAT_POLL_MS,
): BoatGateway {
  return {
    read: async () => (await connected()).machines.getBoatStatus(),
    signIn: async () => (await connected()).machines.signInBoat(),
    cancelSignIn: async () => (await connected()).machines.cancelBoatSignIn(),
    disconnect: async () => (await connected()).machines.disconnectBoat(),
    open,
    pollMs,
  }
}

export function openInBrowser(nativeHost: boolean): (url: string) => void {
  return (url) => {
    if (nativeHost) {
      const link = document.createElement("a")
      link.href = url
      link.rel = "noreferrer"
      link.click()
    } else window.open(url, "_blank", "noopener,noreferrer")
  }
}
