/**
 * The window's gateways as its conversations route to them: the registry's,
 * then one guest-only gateway for each personal gateway the window reaches
 * (`application/reached-gateways.ts`), which only the chats shared from it
 * open in and the index never lists.
 */
import type {
  ManagedWorkspaceGateway,
  MultiGatewayWorkspaceBacking,
  WorkspaceSource,
} from "../../workspace"
import type { ReachedEntry, ReachedGateways } from "../application/reached-gateways"

function guestEntry(entry: ReachedEntry<WorkspaceSource>): ManagedWorkspaceGateway {
  return {
    gatewayId: entry.gatewayId,
    label: entry.title,
    status: entry.live ? "connected" : "connecting",
    workspace: entry.source,
    listed: false,
  }
}

export function withReachedGateways(
  backing: MultiGatewayWorkspaceBacking,
  reached: ReachedGateways<WorkspaceSource>,
): MultiGatewayWorkspaceBacking {
  return {
    ...backing,
    entries: () => [...backing.entries(), ...reached.entries().map(guestEntry)],
    entry: (gatewayId) => {
      const own = backing.entry(gatewayId)
      if (own) return own
      const found = reached.entries().find((entry) => entry.gatewayId === gatewayId)
      return found && guestEntry(found)
    },
    onTopologyChange(listener) {
      let held = reached.entries()
      const offRegistry = backing.onTopologyChange(listener)
      const offReached = reached.subscribe(() => {
        const now = reached.entries()
        if (
          now.length === held.length &&
          now.every(
            (entry, at) =>
              entry.gatewayId === held[at]?.gatewayId && entry.title === held[at]?.title,
          )
        )
          return
        held = now
        listener()
      })
      return () => {
        offRegistry()
        offReached()
      }
    },
  }
}
