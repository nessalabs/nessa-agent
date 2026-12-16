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
  it("defaults to local and unchosen when empty or corrupt", () => {
    const storage = fakeStorage()
    const store = localStorageActiveWorkspaceStore(storage)
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: false })

    storage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, "{not-json")
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: false })

    storage.setItem(
      ACTIVE_WORKSPACE_STORAGE_KEY,
      JSON.stringify({ activeWorkspaceId: "", chosen: "yes" }),
    )
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: false })
  })

  it("round-trips activeWorkspaceId and chosen under the v1 key", () => {
    const storage = fakeStorage()
    const store = localStorageActiveWorkspaceStore(storage)
    store.write({ activeWorkspaceId: "org-acme", chosen: true })
    expect(storage.data.has(ACTIVE_WORKSPACE_STORAGE_KEY)).toBe(true)
    expect(store.read()).toEqual({ activeWorkspaceId: "org-acme", chosen: true })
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
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: false })
    expect(() =>
      store.write({ activeWorkspaceId: "org-acme", chosen: true }),
    ).not.toThrow()
  })
})

describe("memoryActiveWorkspaceStore", () => {
  it("stores and updates active workspace state in memory", () => {
    const store = memoryActiveWorkspaceStore({ chosen: true })
    expect(store.read()).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: true })
    store.write({ activeWorkspaceId: "org-1", chosen: true })
    expect(store.read()).toEqual({ activeWorkspaceId: "org-1", chosen: true })
  })
})
