/**
 * The outside dashboard's one link to Nessa, as a reducer. The program owns
 * it; the gateway owns the key. Model: docs/state/tla/services/client/OutsideAppLink.tla.
 *
 * Every connect carries the link's version. A handle that arrives for an
 * older connect, after the person turned the link off or on again, is closed
 * unread. A revoked key stops the link for good: it never connects again.
 */
export type Link =
  | { readonly phase: "standalone"; readonly version: number }
  | { readonly phase: "connecting"; readonly version: number }
  | { readonly phase: "connected"; readonly version: number }
  | { readonly phase: "stopped"; readonly version: number; readonly why: string }

export type LinkEvent =
  | { readonly type: "connect" }
  | { readonly type: "disconnect" }
  | { readonly type: "opened"; readonly version: number }
  | { readonly type: "failed"; readonly version: number; readonly revoked: boolean }
  | { readonly type: "revoked" }

export const standalone: Link = { phase: "standalone", version: 0 }

/**
 * The next link, whether this event starts a connection (only the connect that
 * leaves standalone does, so each version names one attempt), and whether a
 * handle that just arrived must be closed unread.
 */
export function link(
  state: Link,
  event: LinkEvent,
): { link: Link; open: boolean; close: boolean } {
  const same = { link: state, open: false, close: false }
  switch (event.type) {
    case "connect":
      return state.phase === "standalone"
        ? {
            link: { phase: "connecting", version: state.version + 1 },
            open: true,
            close: false,
          }
        : same
    case "disconnect":
      return state.phase === "connecting" || state.phase === "connected"
        ? {
            link: { phase: "standalone", version: state.version + 1 },
            open: false,
            close: false,
          }
        : same
    case "opened":
      return state.phase === "connecting" && state.version === event.version
        ? {
            link: { phase: "connected", version: state.version },
            open: false,
            close: false,
          }
        : { link: state, open: false, close: true }
    case "failed":
      if (state.phase !== "connecting" || state.version !== event.version) return same
      return {
        link: event.revoked
          ? { phase: "stopped", version: state.version, why: "the key was revoked" }
          : { phase: "standalone", version: state.version },
        open: false,
        close: false,
      }
    case "revoked":
      return state.phase === "connecting" || state.phase === "connected"
        ? {
            link: {
              phase: "stopped",
              version: state.version,
              why: "the key was revoked",
            },
            open: false,
            close: false,
          }
        : same
  }
}
