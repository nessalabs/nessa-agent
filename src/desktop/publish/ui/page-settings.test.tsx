// @vitest-environment jsdom
import { act } from "react"
import { afterEach, describe, expect, it, vi, type Mock } from "vitest"
import {
  initialSidebarView,
  type SidebarViewEvent,
  type SidebarViewState,
} from "../../workspace/model/sidebar-view"
import { CloudRefused } from "../../cloud/model/refusal"
import { SidebarViewProvider } from "../../workspace/ui/chrome/sidebar-view"
import { shareWindow, type ShareWindow } from "../testing/share-window"
import { isOff, maybe, nameOf, pick, press, said, type } from "../testing/share-window"
import { LibraryHost } from "../../library/library-host"
import type { LibraryOpening } from "../../library/open-library"
import { LibraryPlace } from "./library-place"

const tripPage = "page-trip-planner"

let window_: ShareWindow
let went: Mock<(event: SidebarViewEvent) => void>
afterEach(() => window_.close())

async function opened(scene: string, page = tripPage) {
  window_ = shareWindow(scene)
  went = vi.fn<(event: SidebarViewEvent) => void>()
  const state: SidebarViewState = {
    ...initialSidebarView,
    view: "library",
    library: { tab: "artifacts", page },
  }
  await window_.show(
    <SidebarViewProvider value={{ state, dispatch: went }}>
      <LibraryPlace>The whole Library</LibraryPlace>
    </SidebarViewProvider>,
  )
}

const changes = () => window_.sent.map(({ change }) => change)
const tabs = () => [...document.querySelectorAll<HTMLElement>('[role="tab"]')].map(nameOf)

describe("a page's settings", () => {
  it("[PAGEUI-008|test|settings-tabs] shows its rules, people, opens and versions, and leads back", async () => {
    await opened("page-general")
    expect(tabs()).toEqual(["General", "People", "Visits", "Versions", "Builders"])
    expect(said()).toContain("trip-planner-sam.nessa.page")
    expect(said()).not.toContain("The whole Library")
    await press("tab", "People")
    expect(said()).toContain("Maya")
    await press("button", "Library")
    expect(went).toHaveBeenCalledWith({
      type: "showLibrary",
      at: { tab: "artifacts" },
    })
  })

  it("[PAGEUI-008|test|settings-tabs] has no opens for a private page, which the cloud does not count", async () => {
    await opened("page-doc", "page-lisbon-notes")
    expect(tabs()).toEqual(["General", "People", "Versions"])
    await pick("Who can unlock it", "Nessa’s servers too")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "let_servers_read", on: true, understood: true }),
    ])
  })

  it("[PAGEUI-008|test|settings-tabs] has no opens for a page that opens by its link", async () => {
    await opened("page-by-link")
    expect(tabs()).toEqual(["General", "People", "Versions", "Builders"])
  })

  it("[PAGEUI-008|test|visits-chart] adds up the opens of the days shown", async () => {
    await opened("page-visits")
    await press("tab", "Visits")
    expect(said()).toContain("430 opens")
    await pick("Shown days", "Last 7 days")
    expect(said()).toContain("238 opens")
  })

  it("[PAGEUI-008|test|go-back-version] brings an earlier version back", async () => {
    await opened("publish-versions")
    await press("tab", "Versions")
    expect(said()).toContain("Votes on every idea")
    await press("button", "Go back to this")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "make_live", releaseId: "trip-planner-2" }),
    ])
    expect((await window_.source.page(tripPage)).liveVersion).toBe(2)
  })

  it("[PAGEUI-008|test|earlier-copies] goes back to what people had added before", async () => {
    await opened("people-history")
    await press("tab", "People")
    await press("button", "Earlier copies")
    expect(said()).toContain("Kept before Maya went back")
    await press("button", "Go back to this")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "go_back_to_content", copyId: "copy-3" }),
    ])
  })

  it("[PAGEUI-008|test|settings-gone] says when the page is gone", async () => {
    await opened("page-general", "page-nobody-has")
    expect(said()).toContain("This page was deleted.")
    expect(tabs()).toEqual([])
  })

  it("[PAGEUI-007|test|delete-asks] names the page, who is there and what is lost before it deletes", async () => {
    await opened("page-delete")
    await press("button", "Delete…")
    expect(said()).toContain("Delete Trip planner?")
    expect(said()).toContain("2 here now")
    expect(said()).toContain("what people added on the page is deleted")
    await press("button", "Cancel")
    expect(changes()).toEqual([])
    expect(maybe("dialog", "Delete Trip planner?")).toBeUndefined()
  })

  it("[PAGEUI-007|test|delete-done] goes back to the Library once the page is gone", async () => {
    await opened("page-delete")
    await press("button", "Delete…")
    window_.setWeather({ kind: "slow" })
    await press("button", "Delete")
    expect(isOff("button", "Deleting…")).toBe(true)
    expect(maybe("button", "Cancel")).toBeUndefined()
    expect(went).not.toHaveBeenCalled()
    window_.setWeather({ kind: "fine" })
    await window_.passTime()
    await window_.passTime()
    expect(changes()).toEqual([expect.objectContaining({ kind: "delete" })])
    expect(went).toHaveBeenCalledWith({
      type: "showLibrary",
      at: { tab: "artifacts" },
    })
  })

  it("[PAGEUI-005|test|refusal-stays-put] a refusal is not carried to another tab", async () => {
    await opened("build-member")
    await press("switch", "Use it together, live")
    expect(said()).toContain("You can’t do this here.")
    await press("tab", "Versions")
    expect(said()).not.toContain("You can’t do this here.")
  })

  it("[PAGEUI-005|test|one-press-per-page] an open change on one tab holds the others", async () => {
    await opened("publish-versions")
    window_.setWeather({ kind: "lost" })
    await press("switch", "Let others make their own copy")
    window_.setWeather({ kind: "fine" })
    await press("tab", "Versions")
    expect(isOff("button", "Go back to this")).toBe(true)
    await press("button", "Try again")
    expect(isOff("button", "Go back to this")).toBe(false)
  })

  it("[PAGEUI-008|test|settings-tabs] shows who builds an app, and has no builders for a doc", async () => {
    await opened("build-builders")
    await press("tab", "Builders")
    expect(maybe("textbox", "Invite a builder by email")).toBeDefined()
    await window_.close()
    await opened("page-doc", "page-lisbon-notes")
    expect(tabs()).not.toContain("Builders")
  })

  it("[PAGEUI-007|test|only-copy] promises no copy when none is on this computer", async () => {
    await opened("page-delete")
    await press("button", "Delete…")
    expect(said()).toContain("Your own copy stays in your Library.")
    await press("button", "Cancel")
    const { page } = window_.source
    window_.replace({
      page: async (pageId) => {
        const { artifact: _, ...rest } = await page(pageId)
        return rest
      },
    })
    const { change: over } = await page("page-trip-planner")
    await act(async () =>
      window_.source.change("elsewhere", {
        kind: "set_options",
        pageId: "page-trip-planner",
        over,
        options: { copies: true, searchable: false },
      }),
    )
    await press("button", "Delete…")
    expect(said()).toContain("There is no copy of it on this computer.")
    expect(said()).not.toContain("Your own copy stays")
  })

  it("[PAGEUI-005|test|one-read] keeps one read of the page and one lost press for every part of it", async () => {
    await opened("build-draft")
    const reads = vi.spyOn(window_.source, "page")
    window_.setWeather({ kind: "lost" })
    await press("switch", "Let others make their own copy")
    window_.setWeather({ kind: "offline" })
    expect(isOff("button", "Delete…")).toBe(true)
    await press("tab", "Builders")
    expect(said().match(/Try again/g)).toHaveLength(1)
    expect(isOff("button", "Close draft")).toBe(true)
    window_.setWeather({ kind: "fine" })
    reads.mockClear()
    await press("button", "Try again")
    expect(new Set(window_.sent.map(({ id }) => id)).size).toBe(1)
    expect(reads).toHaveBeenCalledTimes(1)
    expect(isOff("button", "Close draft")).toBe(false)
    await press("tab", "General")
    reads.mockClear()
    await press("button", "Delete…")
    expect(reads).not.toHaveBeenCalled()
  })

  it("[PAGEUI-005|test|put-aside] a cancelled delete is not offered again anywhere", async () => {
    await opened("build-draft")
    await press("button", "Delete…")
    window_.replace({
      change: async () => {
        throw new CloudRefused({ kind: "unanswered" })
      },
    })
    await press("button", "Delete")
    expect(said()).toContain("deleting the page may have gone through")
    await press("button", "Cancel")
    expect(maybe("button", "Try again")).toBeUndefined()
    await press("tab", "Builders")
    expect(maybe("button", "Try again")).toBeUndefined()
  })

  it("[PAGEUI-005|test|put-aside] a lost press named on another tab can be put aside there", async () => {
    await opened("build-draft")
    window_.replace({
      change: async () => {
        throw new CloudRefused({ kind: "unanswered" })
      },
    })
    await press("switch", "Let others make their own copy")
    await press("tab", "Builders")
    expect(said()).toContain("so a changed rule may have gone through")
    expect(isOff("button", "Close draft")).toBe(true)
    await press("button", "See what’s there now")
    expect(isOff("button", "Close draft")).toBe(false)
    expect(said()).not.toContain("may have gone through")
  })

  it("[PAGEUI-005|test|refusal-stays-behind] a refused invite is not said over a merge", async () => {
    await opened("build-merge")
    await press("tab", "Builders")
    window_.replace({
      change: async () => {
        throw new CloudRefused({ kind: "paused" })
      },
    })
    await type("Invite a builder by email", "ana@example.com")
    await press("button", "Invite")
    expect(said()).toContain("Publishing is paused")
    await press("button", "Merge…")
    expect(said()).toContain("published first")
    expect(said()).not.toContain("Publishing is paused")
  })

  it("[PAGEUI-008|test|settings-in-tabs] opens and leads back where the Library is a tab", async () => {
    window_ = shareWindow("page-general")
    let opening: LibraryOpening | undefined = { tab: "recents", page: tripPage }
    let shown = true
    const dispatch = vi.fn()
    const show = () =>
      window_.show(
        <SidebarViewProvider value={{ state: initialSidebarView, dispatch }}>
          <LibraryHost.Provider
            value={{
              openTab: () => {},
              shown,
              opening,
              openingTaken: () => (opening = undefined),
            }}
          >
            <LibraryPlace>The whole Library</LibraryPlace>
          </LibraryHost.Provider>
        </SidebarViewProvider>,
      )
    await show()
    await show()
    expect(opening).toBeUndefined()
    expect(said()).toContain("trip-planner-sam.nessa.page")
    shown = false
    await show()
    expect(said()).toBe("")
    shown = true
    await show()
    await press("button", "Library")
    expect(dispatch).toHaveBeenCalledWith({ type: "showLibrary", at: { tab: "recents" } })
    opening = { tab: "recents" }
    await show()
    expect(said()).toContain("The whole Library")
    expect(opening).toEqual({ tab: "recents" })
  })
})
