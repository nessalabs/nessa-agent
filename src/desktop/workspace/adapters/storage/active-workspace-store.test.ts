import { describe, expect, it } from "vitest"
import {
  ACTIVE_WORKSPACE_STORAGE_KEY,
  localStorageActiveWorkspaceStore,
  memoryActiveWorkspaceStore,
  type ActiveWorkspaceStorage,
} from "./active-workspace-store"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"

function fakeStorage(): ActiveWorkspaceStorage & { data: Map<string, string> } {
  const data = new Map<string, string>()
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, value)
    },
  }
}

describe("localStorageActiveWorkspaceStore", () => {
  it("defaults to local when empty or corrupt", () => {
    const storage = fakeStorage()
    const store = localStorageActiveWorkspaceStore(storage)
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })

    storage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, "{not-json")
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })

    storage.setItem(
      ACTIVE_WORKSPACE_STORAGE_KEY,
      JSON.stringify({ activeWorkspaceId: "" }),
    )
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })
  })

  it("round-trips activeWorkspaceId under the v1 key", () => {
    const storage = fakeStorage()
    const store = localStorageActiveWorkspaceStore(storage)
    store.write({ activeWorkspaceId: "org-acme" })
    expect(storage.data.has(ACTIVE_WORKSPACE_STORAGE_KEY)).toBe(true)
    expect(store.read()).toEqual({ activeWorkspaceId: "org-acme" })
  })

  it("survives throwing storage", () => {
    const throwing: ActiveWorkspaceStorage = {
      getItem: () => {
        throw new Error("denied")
      },
      setItem: () => {
        throw new Error("quota")
      },
    }
    const store = localStorageActiveWorkspaceStore(throwing)
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })
    expect(() => store.write({ activeWorkspaceId: "org-acme" })).not.toThrow()
  })
})

describe("memoryActiveWorkspaceStore", () => {
  it("stores and updates active workspace state in memory", () => {
    const store = memoryActiveWorkspaceStore()
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })
    store.write({ activeWorkspaceId: "org-1" })
    expect(store.read()).toEqual({ activeWorkspaceId: "org-1" })
  })
})
