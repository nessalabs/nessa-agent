/**
 * Browser storage and in-memory persistence adapters for the active workspace
 * selection (`ActiveWorkspaceStore`, Gate 9).
 */
import type { ActiveWorkspaceStore } from "../../application/active-workspace"
import {
  initialActiveWorkspaceState,
  type ActiveWorkspaceState,
} from "../../model/active-workspace"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"

export const ACTIVE_WORKSPACE_STORAGE_KEY = "nessa.desktop.activeWorkspace.v1"

export type ActiveWorkspaceStorage = Pick<Storage, "getItem" | "setItem">

function browserStorage(): ActiveWorkspaceStorage | null {
  try {
    if (typeof window === "undefined" || !window.localStorage) return null
    return window.localStorage
  } catch {
    return null
  }
}

function parseState(raw: string | null): ActiveWorkspaceState {
  if (!raw) return initialActiveWorkspaceState
  try {
    const parsed: unknown = JSON.parse(raw)
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      return initialActiveWorkspaceState
    }
    const record = parsed as Record<string, unknown>
    const rawId = Object.hasOwn(record, "activeWorkspaceId")
      ? record.activeWorkspaceId
      : undefined
    const rawChosen = Object.hasOwn(record, "chosen") ? record.chosen : undefined
    const activeWorkspaceId =
      typeof rawId === "string" && rawId.trim() !== "" ? rawId.trim() : LOCAL_GATEWAY_ID
    const chosen = typeof rawChosen === "boolean" ? rawChosen : false
    return { activeWorkspaceId, chosen }
  } catch {
    return initialActiveWorkspaceState
  }
}

export function localStorageActiveWorkspaceStore(
  storage: ActiveWorkspaceStorage | null = browserStorage(),
): ActiveWorkspaceStore {
  return {
    read(): ActiveWorkspaceState {
      if (!storage) return initialActiveWorkspaceState
      try {
        return parseState(storage.getItem(ACTIVE_WORKSPACE_STORAGE_KEY))
      } catch {
        return initialActiveWorkspaceState
      }
    },
    write(state: ActiveWorkspaceState): void {
      if (!storage) return
      try {
        storage.setItem(
          ACTIVE_WORKSPACE_STORAGE_KEY,
          JSON.stringify({
            activeWorkspaceId:
              state.activeWorkspaceId.trim() !== ""
                ? state.activeWorkspaceId
                : LOCAL_GATEWAY_ID,
            chosen: Boolean(state.chosen),
          }),
        )
      } catch {
        // Storage refusal (e.g. private mode / quota) is survivable.
      }
    },
  }
}

export function memoryActiveWorkspaceStore(
  initial: Partial<ActiveWorkspaceState> = {},
): ActiveWorkspaceStore {
  let current: ActiveWorkspaceState = {
    activeWorkspaceId: initial.activeWorkspaceId ?? LOCAL_GATEWAY_ID,
    chosen: initial.chosen ?? false,
  }
  return {
    read: () => current,
    write: (state) => {
      current = {
        activeWorkspaceId: state.activeWorkspaceId,
        chosen: state.chosen,
      }
    },
  }
}
