import { describe, expect, it } from "vitest"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { CopyState } from "../../cloud/model/copies"
import type { PageLink } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import {
  placeOfRow,
  rowsWhere,
  syncingOn,
  whereChoices,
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
    expect(placeOfRow(shared, known("published", "copied"))).toBeNull()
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

  it("[LIBACT-006|test|syncing-known] offers to turn off only what is on", () => {
    expect(syncingOn("off")).toBe(false)
    expect(syncingOn("stopping")).toBe(false)
    expect(syncingOn("up_to_date")).toBe(true)
  })

  it("[LIBACT-006|test|one-part-only] answers from the part that is there", () => {
    const all = { rows: [row], unknown: false }
    const none = { rows: [], unknown: false }
    const pagesOnly: PlacesKnown = { ...known("not", undefined), copies: "absent" }
    expect(whereChoices(pagesOnly, "any")).toEqual(["any", "published"])
    expect(whereChoices(pagesOnly, "synced")).toEqual(["any", "published", "synced"])
    expect(rowsWhere([row], pagesOnly, "published")).toEqual(none)
    expect(rowsWhere([row], pagesOnly, "synced")).toEqual(none)
    const copiesOnly: PlacesKnown = { ...known("not", "copied"), pages: "absent" }
    expect(whereChoices(copiesOnly, "any")).toEqual(["any", "synced", "only_here"])
    expect(rowsWhere([row], copiesOnly, "synced")).toEqual(all)
    expect(rowsWhere([row], known("not", undefined), "published")).toEqual(none)
    expect(rowsWhere([row], known("published", undefined), "synced")).toEqual(none)
  })
})

describe("what a card's menu offers", () => {
  const facts: RowFacts = {
    opens: true,
    inChat: true,
    page: undefined,
    copy: undefined,
    moves: { to: [], outOf: null },
    renames: false,
    pageSettings: false,
    canCopy: true,
  }
  const kinds = (more: Partial<RowFacts>) =>
    rowActions({ ...facts, ...more }).map((group) => group.map((each) => each.kind))

  it("[LIBRARY-030|test|no-chat-to-open] opens nothing for an artifact no chat shows", () => {
    expect(kinds({ inChat: false, copy: "copied" })).toEqual([["open"], ["sync"]])
    expect(kinds({ opens: false, inChat: false, copy: "copied" })).toEqual([["sync"]])
  })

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
    expect(kinds({ page, canCopy: false })).toEqual([["open", "chat"]])
    const sync = (copy: CopyState) => rowActions({ ...facts, copy })[1]?.[0]
    expect(sync("copied")).toEqual({ kind: "sync", on: false })
    expect(sync("waiting")).toEqual({ kind: "sync", on: false })
    expect(sync("only_here")).toEqual({ kind: "sync", on: true })
    expect(sync("failed")).toEqual({ kind: "sync", on: true })
    expect(sync("off")).toEqual({ kind: "setUpSyncing" })
    expect(sync("not_copyable")).toBeUndefined()
    expect(kinds({ renames: true })).toEqual([["open", "chat"], ["rename"]])
  })
})
