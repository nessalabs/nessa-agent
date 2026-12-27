// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import {
  LinkedFolderError,
  type LinkedFolders,
  type PathPicker,
} from "../../application/ports"
import { fakeSource, keptFilter, roomyGrid, settle } from "../../testing"
import { LinkedFoldersSetting } from "./linked-folders"

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.restoreAllMocks()
})

async function shown({
  link,
  list,
  picked = "/work/figures",
  picker = true,
}: {
  link?: LinkedFolders["link"]
  list?: (linked: readonly string[]) => Promise<readonly string[]>
  picked?: string | null
  picker?: boolean
} = {}) {
  let linked = ["/work/brand"]
  const folders: LinkedFolders = {
    list: async () => (list ? list(linked) : linked),
    link:
      link ??
      (async (_project, path) => {
        linked = [...linked, path]
      }),
    unlink: async (_project, path) => {
      linked = linked.filter((each) => each !== path)
    },
    answer: async () => {},
  }
  const paths: PathPicker = {
    home: async () => null,
    folder: async () => picked,
    resources: async () => [],
  }
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    linkedFolders: folders,
    ...(picker ? { paths } : {}),
  })
  await act(async () =>
    root.render(
      <Provider store={store}>
        <LinkedFoldersSetting channelId="desktop" />
      </Provider>,
    ),
  )
  await act(settle)
}
const rows = () =>
  [...host.querySelectorAll("[data-linked-folder]")].map((row) =>
    row.getAttribute("data-linked-folder"),
  )
const press = async (selector: string) => {
  const button = host.querySelector<HTMLButtonElement>(selector)
  if (!button) throw new Error(`no ${selector}`)
  await act(async () => button.click())
  await act(settle)
}

describe("FOLDERLINK-008: linked folders in project settings", () => {
  it("lists them, links the one that is chosen and takes one back", async () => {
    await shown()
    expect(rows()).toEqual(["/work/brand"])
    await press("[data-link-folder]")
    expect(rows()).toEqual(["/work/brand", "/work/figures"])
    await press('[aria-label="Unlink brand"]')
    expect(rows()).toEqual(["/work/figures"])
  })

  it("changes nothing when choosing is called off", async () => {
    await shown({ picked: null })
    await press("[data-link-folder]")
    expect(rows()).toEqual(["/work/brand"])
    expect(host.querySelector("[role=alert]")).toBeNull()
  })

  it("says why a folder wasn't linked, and keeps the list", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    await shown({ link: () => Promise.reject(new LinkedFolderError("not-allowed")) })
    await press("[data-link-folder]")
    expect(host.querySelector("[role=alert]")?.textContent).toBe(
      "You can’t change this project.",
    )
    expect(rows()).toEqual(["/work/brand"])
  })

  it("says who sees them when the list is refused, with nothing to press", async () => {
    await shown({ list: () => Promise.reject(new LinkedFolderError("not-allowed")) })
    expect(host.querySelector("[role=status]")?.textContent).toBe(
      "Only someone who can change this project sees its linked folders.",
    )
    expect(host.querySelectorAll("button")).toHaveLength(0)
  })

  it("shows no folders any more to someone who may no longer change the project", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    let isAllowed = true
    await shown({
      list: async (linked) => {
        if (!isAllowed) throw new LinkedFolderError("not-allowed")
        return linked
      },
    })
    expect(rows()).toEqual(["/work/brand"])
    isAllowed = false
    await press("[data-link-folder]")
    expect(rows()).toEqual([])
    expect(host.querySelector("[role=status]")?.textContent).toContain("Only someone who")
    expect(host.querySelectorAll("button")).toHaveLength(0)
  })

  it("says the list may be old when it can't be read again after a change", async () => {
    let reads = 0
    await shown({
      list: async (linked) => {
        reads += 1
        if (reads === 2) throw new LinkedFolderError("unavailable")
        return linked
      },
    })
    await press('[aria-label="Unlink brand"]')
    expect(rows()).toEqual(["/work/brand"])
    const said = host.querySelector("[role=status]")
    expect(said?.textContent).toContain("This list may be old.")
    const again = [...host.querySelectorAll("button")].find(
      (each) => each.textContent === "Try again",
    )
    await act(async () => again?.click())
    await act(settle)
    expect(rows()).toEqual([])
    expect(host.querySelector("[role=status]")).toBeNull()
  })

  it("offers no choosing where the system has no picker", async () => {
    await shown({ picker: false })
    expect(rows()).toEqual(["/work/brand"])
    expect(host.querySelector("[data-link-folder]")).toBeNull()
  })
})
