import { describe, expect, it } from "vitest"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { CopyState } from "../../cloud/model/copies"
import type { PageLink } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import {
  placeOfRow,
  rowsWhere,
  syncingOf,
  whereNote,
  type PlacesKnown,
} from "./library-where"
import { rowActions, type RowFacts } from "./row-actions"

const row = { gatewayId: "a", artifactId: "x", reach: "own" } as const
const page: PageLink = { pageId: "p", url: "https://x" }
const known = (
  published: "published" | "not" | undefined,
  copy: CopyState | undefined,
): PlacesKnown => ({
  pages: new Map(
    published ? [[artifactRefKey(row), published === "published" ? page : null]] : [],
  ),
  copies: new Map(copy ? [[artifactRefKey(row), copy]] : []),
})

describe("the grey word and the Where filter", () => {
  const words: readonly (readonly [PlacesKnown, LibraryWhere, string | undefined])[] = [
    [known("published", "copied"), "any", "Published"],
    [known("published", "copied"), "published", undefined],
    [known("not", "copied"), "any", undefined],
    [known("not", "only_here"), "any", "Only here"],
    [known("not", "waiting"), "any", "Only here"],
    [known("not", "only_here"), "only_here", undefined],
    [known("not", "off"), "any", undefined],
    [known("not", undefined), "any", undefined],
    [known(undefined, "only_here"), "any", undefined],
    [known("published", undefined), "any", "Published"],
    [{ pages: undefined, copies: undefined }, "any", undefined],
    [
      { pages: undefined, copies: known("published", "only_here").copies },
      "any",
      undefined,
    ],
  ]
  it.each(words)("[LIBACT-005|test|one-word] %# says %3$s", (places, where, word) => {
    expect(whereNote(row, places, where)).toBe(word)
  })

  it("[LIBACT-005|test|shared-rows] says nothing about what someone else shared", () => {
    const shared = { ...row, reach: "share" } as const
    expect(placeOfRow(shared, known("published", "copied"))).toBeUndefined()
    expect(rowsWhere([shared], known("published", "copied"), "published")).toEqual({
      rows: [],
      unknown: false,
    })
  })

  it("[LIBACT-006|test|unknown-is-not-nothing] tells an unread place from an empty one", () => {
    expect(rowsWhere([row], known(undefined, undefined), "synced")).toEqual({
      rows: [],
      unknown: true,
    })
    expect(rowsWhere([row], known("not", "only_here"), "synced")).toEqual({
      rows: [],
      unknown: false,
    })
    expect(rowsWhere([row], known("not", "copied"), "synced").rows).toEqual([row])
  })

  it("[LIBACT-006|test|syncing-known] knows whether syncing is on only once a state is read", () => {
    expect(syncingOf(known(undefined, undefined))).toBeUndefined()
    expect(syncingOf(known("not", "off"))).toBe(false)
    expect(syncingOf(known("not", "only_here"))).toBe(true)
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
    expect(kinds({ page: page, copy: "copied" })).toEqual([
      ["open", "chat"],
      ["copyLink"],
    ])
    expect(kinds({ page: page, pageSettings: true })[1]).toEqual([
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
