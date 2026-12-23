import {
  BoatErrorCode,
  refusalCode,
  type BoatStatus,
  type ClientGroups,
} from "@nessa/client/internal"
/** Narrow settings dependency. Boat is connected only by Sign in with Boat:
 * the gateway holds the sign-in, and the window never sees a token. */
export interface BoatGateway {
  read(): Promise<BoatStatus>
  /** Begin Sign in with Boat on the gateway; its status names the page to open. */
  signIn(): Promise<BoatStatus>
  cancelSignIn(): Promise<BoatStatus>
  disconnect(): Promise<BoatStatus>
  /** Open Boat's sign-in page in the person's own browser. */
  open(url: string): void
  /** How often a sign-in in progress is read again. */
  readonly pollMs: number
}
export function boatSignInUnavailable(cause: unknown): boolean {
  return refusalCode(cause) === BoatErrorCode.BoatSignInUnavailable
}

export function boatGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
  open: (url: string) => void,
  pollMs = 2000,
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

/**
 * Boat's page in the person's browser. In the app a plain link's navigation
 * is handed to the system browser and the window stays where it is
 * (`src-tauri/src/links.rs`), while `window.open` is not seen there; in a
 * browser tab a new tab is the browser.
 */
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
