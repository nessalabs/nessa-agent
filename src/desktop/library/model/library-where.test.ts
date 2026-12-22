import { describe, expect, it } from "vitest"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { CopyState } from "../../cloud/model/copies"
import type { PublishedPage } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import {
  livePages,
  placeOfRow,
  rowsWhere,
  syncingOf,
  whereNote,
  type PlacesKnown,
} from "./library-where"
import { rowActions, type RowFacts } from "./row-actions"

const row = { gatewayId: "a", artifactId: "x", reach: "own" } as const
const page = (state: PublishedPage["state"]) =>
  ({ pageId: "p", artifact: row, state, url: "https://x" }) as unknown as PublishedPage
const known = (
  state: PublishedPage["state"] | undefined,
  copy: CopyState | undefined,
): PlacesKnown => ({
  pages: livePages(state ? [page(state)] : []),
  copies: new Map(copy ? [[artifactRefKey(row), copy]] : []),
})

describe("the grey word and the Where filter", () => {
  const words: readonly (readonly [PlacesKnown, LibraryWhere, string | undefined])[] = [
    [known("live", "copied"), "any", "Published"],
    [known("live", "copied"), "published", undefined],
    [known("down", "copied"), "any", undefined],
    [known(undefined, "copied"), "any", undefined],
    [known(undefined, "only_here"), "any", "Only here"],
    [known(undefined, "waiting"), "any", "Only here"],
    [known(undefined, "only_here"), "only_here", undefined],
    [known(undefined, "off"), "any", undefined],
    [known(undefined, undefined), "any", undefined],
    [{ pages: undefined, copies: undefined }, "any", undefined],
    [{ pages: undefined, copies: known("live", "only_here").copies }, "any", undefined],
  ]
  it.each(words)("[LIBACT-005|test|one-word] %# says %3$s", (places, where, word) => {
    expect(whereNote(row, places, where)).toBe(word)
  })

  it("[LIBACT-005|test|shared-rows] says nothing about what someone else shared", () => {
    const shared = { ...row, reach: "share" } as const
    expect(placeOfRow(shared, known("live", "copied"))).toBeUndefined()
    expect(rowsWhere([shared], known("live", "copied"), "published")).toEqual({
      rows: [],
      unknown: false,
    })
  })

  it("[LIBACT-006|test|unknown-is-not-nothing] tells an unread place from an empty one", () => {
    expect(rowsWhere([row], known(undefined, undefined), "synced")).toEqual({
      rows: [],
      unknown: true,
    })
    expect(rowsWhere([row], known(undefined, "only_here"), "synced")).toEqual({
      rows: [],
      unknown: false,
    })
    expect(rowsWhere([row], known(undefined, "copied"), "synced").rows).toEqual([row])
  })

  it("[LIBACT-006|test|syncing-known] knows whether syncing is on only once a state is read", () => {
    expect(syncingOf(known(undefined, undefined))).toBeUndefined()
    expect(syncingOf(known(undefined, "off"))).toBe(false)
    expect(syncingOf(known(undefined, "only_here"))).toBe(true)
  })
})

describe("what a card's menu offers", () => {
  const facts: RowFacts = {
    page: undefined,
    copy: undefined,
    moves: { to: [], outOf: null },
    pageSettings: false,
  }
  const kinds = (more: Partial<RowFacts>) =>
    rowActions({ ...facts, ...more }).map((group) => group.map((each) => each.kind))

  it("[LIBACT-007|test|menu-by-state] offers what the artifact's state allows", () => {
    expect(kinds({})).toEqual([["open", "chat"]])
    expect(kinds({ page: page("live"), copy: "copied" })).toEqual([
      ["open", "chat"],
      ["copyLink"],
    ])
    expect(kinds({ page: page("live"), pageSettings: true })[1]).toEqual([
      "copyLink",
      "pageSettings",
    ])
    const sync = (copy: CopyState) => rowActions({ ...facts, copy })[1]?.[0]
    expect(sync("copied")).toEqual({ kind: "sync", on: false })
    expect(sync("waiting")).toEqual({ kind: "sync", on: false })
    expect(sync("only_here")).toEqual({ kind: "sync", on: true })
    expect(sync("failed")).toEqual({ kind: "sync", on: true })
    expect(sync("off")).toEqual({ kind: "setUpSyncing" })
    expect(sync("not_copyable")).toBeUndefined()
  })
})
