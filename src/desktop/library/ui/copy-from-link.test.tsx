// @vitest-environment jsdom
import { act, useReducer } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../cloud/adapters/in-memory/sample-cloud"
import { standInWorld } from "../../cloud/testing/stand-in-world"
import { CloudProvider } from "../../cloud/ui/cloud-sources"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../../publish"
import {
  libraryStart,
  projectPlace,
  stepLibraryPlace,
  type LibraryPlace,
} from "../model/library-place"
import type { LibraryFolder } from "../model/library-folders"
import { CloudRefused } from "../../cloud/model/refusal"
import type { BringFrom } from "../../publish/model/bring"
import { refusalWords } from "../../publish/ui/refusal-words"
import type { Channel } from "../../workspace/model/workspace-index"
import type { Part } from "../model/library-where"
import type { PageLink } from "../../publish/model/page"
import type { ArtifactVersion } from "../../workspace/model/artifacts"
import { LibraryHost } from "../library-host"
import { useCopyFromLink, useOpenCopy } from "./copy-from-link"

const appUrl = "https://sprint-board-sam.nessa.page"
const read: Part<PageLink> = new Map()
const channel = (id: string, name: string): Channel => ({
  id,
  name,
  sectionId: "",
  private: false,
  topic: "",
})
const channels: readonly Channel[] = [
  channel("trips", "Trips"),
  channel("gw:box:far", "Far"),
]
const folders: readonly LibraryFolder[] = [
  { gatewayId: "local", folderId: "team", name: "Team", reach: "own" },
  {
    gatewayId: "local",
    folderId: "lisbon",
    name: "Lisbon",
    reach: "own",
    channelId: "trips",
  },
  { gatewayId: "box", folderId: "away", name: "Away", reach: "own" },
]

let host: HTMLElement
let root: Root
let ids = 0

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal("requestAnimationFrame", (run: () => void) => setTimeout(run, 0))
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

function Page({
  place,
  pages,
  copied,
  kept,
  projects,
}: {
  place: LibraryPlace
  pages: Part<PageLink>
  kept: readonly LibraryFolder[]
  projects: readonly Channel[]
  copied: (artifact: ArtifactRef) => void
}) {
  const places = {
    offered: true,
    syncing: undefined,
    known: { pages, copies: "absent" as const },
    unread: false,
    busy: false,
    retry: () => {},
    sync: () => {},
  }
  const [at, go] = useReducer(stepLibraryPlace, place)
  const { making, box, add } = useCopyFromLink(
    { place: at, go, places, folders: { all: kept } },
    projects,
    copied,
  )
  return (
    <>
      <button ref={add}>New</button>
      <output>{`${at.tab} ${at.where} ${at.project} ${at.folder?.folderId}`}</output>
      {making.copy ? <button onClick={making.copy}>Copy from a link…</button> : null}
      {box}
    </>
  )
}

function publishing(): PublishSource {
  const scene = sampleCloudScene("?cloud=publish-live")
  const publish = scene && sampleCloud(scene, standInWorld().ports).publish
  if (!publish) throw new Error("The scene has no publishing")
  return publish
}

const button = (name: string) =>
  [...document.querySelectorAll("button")].find((each) => each.textContent === name)
const press = async (name: string) => {
  await act(async () => button(name)?.click())
  await act(async () => new Promise((done) => setTimeout(done, 5)))
}
const show = (
  publish: PublishSource,
  place: LibraryPlace,
  pages: Part<PageLink>,
  copied: (artifact: ArtifactRef) => void = () => {},
  kept: readonly LibraryFolder[] = folders,
  projects: readonly Channel[] = channels,
) =>
  act(async () =>
    root.render(
      <CloudProvider sources={{ publish }} newId={() => `press-${(ids += 1)}`}>
        <Page
          key={JSON.stringify([place, pages])}
          place={place}
          pages={pages}
          copied={copied}
          kept={kept}
          projects={projects}
        />
      </CloudProvider>,
    ),
  )

async function typeLink() {
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Link to the app"]',
  )
  if (!field) throw new Error("No link field")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      appUrl,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("[LIBACT-009|test|only-where-it-lands] offers a copy only in a place on this computer, once pages can be read", async () => {
  const publish = publishing()
  const offered = async (place: LibraryPlace, pages: Part<PageLink>) => {
    await show(publish, place, pages)
    return button("Copy from a link…") !== undefined
  }
  expect(await offered(libraryStart, read)).toBe(true)
  expect(await offered(libraryStart, "absent")).toBe(false)
  expect(await offered(libraryStart, undefined)).toBe(false)
  expect(await offered(projectPlace("trips"), read)).toBe(true)
  expect(await offered(projectPlace("trips"), "absent")).toBe(false)
  expect(await offered(projectPlace("gw:box:far"), read)).toBe(false)
  const inFolder = (gatewayId: string, folderId: string) => ({
    ...libraryStart,
    folder: { gatewayId, folderId },
  })
  expect(await offered(inFolder("local", "team"), read)).toBe(true)
  expect(await offered(inFolder("box", "away"), read)).toBe(false)
})

it("[LIBACT-009|test|copied-once] closes the box, tells the Library once and gives focus back", async () => {
  const publish = publishing()
  const page = await publish.page("page-sprint-board")
  await publish.change("allow", {
    kind: "set_options",
    pageId: page.pageId,
    over: page.change,
    options: { ...page.options, copies: true },
  })
  const copied = vi.fn()
  await show(publish, { ...libraryStart, where: "published" }, read, copied)
  await press("Copy from a link…")
  await typeLink()
  await press("Make a copy")
  expect(copied).toHaveBeenCalledTimes(1)
  expect(copied).toHaveBeenCalledWith({
    gatewayId: "local",
    artifactId: expect.any(String),
  })
  expect(document.querySelector("output")?.textContent).toBe(
    "artifacts any null undefined",
  )
  expect(document.querySelector('input[aria-label="Link to the app"]')).toBeNull()
  expect(document.activeElement).toBe(button("New"))
})

function pending<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: Error) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

it("[LIBACT-009|test|copy-opens] opens the copy once it is read, unless the Library is left first", async () => {
  const copy = { gatewayId: "local", artifactId: "copy-1" }
  const version: ArtifactVersion = {
    artifactId: "copy-1",
    version: 1,
    name: "sprint-board.html",
    digest: "d1",
    mediaType: "text/html",
    size: 12,
    author: { kind: "person", person: "sam" },
    recordedAt: 1,
  }
  const openTab = vi.fn()
  let answer = pending<ArtifactVersion>()
  const newest = vi.fn(async () => ({
    version: await answer.promise,
    named: false,
    edits: [],
    change: 1,
    editable: true,
  }))
  const source = { newest }
  function Opener() {
    const open = useOpenCopy(source)
    return <button onClick={() => open(copy)}>Open</button>
  }
  const library = (shown: boolean) =>
    act(async () =>
      root.render(
        <LibraryHost.Provider
          value={{ openTab, shown, opening: undefined, openingTaken: () => {} }}
        >
          <Opener />
        </LibraryHost.Provider>,
      ),
    )

  await library(true)
  await press("Open")
  expect(newest).toHaveBeenCalledWith(copy)
  await act(async () => answer.resolve(version))
  expect(openTab).toHaveBeenCalledTimes(1)
  expect(openTab).toHaveBeenCalledWith({ ...version, gatewayId: "local" })

  answer = pending()
  await press("Open")
  await library(false)
  await library(true)
  await act(async () => answer.resolve(version))
  expect(openTab).toHaveBeenCalledTimes(1)

  answer = pending()
  await press("Open")
  await act(async () => answer.reject(new Error("offline")))
  expect(openTab).toHaveBeenCalledTimes(1)
})

const trigger = () =>
  document.querySelector<HTMLButtonElement>('button[aria-label^="Put it in"]')

async function choose(label: string) {
  if (trigger()?.disabled !== false) throw new Error("The place can’t be changed")
  await act(async () => {
    trigger()?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    )
  })
  const item = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
    (each) => each.textContent === label,
  )
  if (!item) throw new Error(`${label} is not offered`)
  await act(async () => item.click())
}

const brought = { artifact: { gatewayId: "local", artifactId: "copy-1" }, version: 1 }

const where = () => document.querySelector("output")?.textContent

it("[LIBACT-009|test|copy-goes-where-the-person-is] starts on the open place, takes another, and shows where the copy went", async () => {
  const asked: BringFrom[] = []
  const publish: PublishSource = {
    ...publishing(),
    bring: async (_, from) => {
      asked.push(from)
      return brought
    },
  }
  const team = { gatewayId: "local", folderId: "team" }
  await show(publish, { ...libraryStart, tab: "artifacts", folder: team }, read)
  await press("Copy from a link…")
  expect(trigger()?.textContent).toBe("Team")
  await typeLink()
  await press("Make a copy")
  expect(asked).toEqual([{ kind: "copy", url: appUrl, place: { folderId: "team" } }])
  expect(where()).toBe("artifacts any null team")

  await show(publish, projectPlace("trips"), read)
  await press("Copy from a link…")
  expect(trigger()?.textContent).toBe("Trips")
  await typeLink()
  await choose("Trips › Lisbon")
  await press("Make a copy")
  expect(asked[1]).toMatchObject({ place: { folderId: "lisbon" } })
  expect(where()).toBe("artifacts any trips lisbon")
})

it("[LIBACT-009|test|copy-place-gone] says when the chosen place is gone, and makes the copy in another", async () => {
  const asked: { id: string; from: BringFrom }[] = []
  const publish: PublishSource = {
    ...publishing(),
    bring: async (id, from) => {
      asked.push({ id, from })
      if (asked.length === 1) throw new CloudRefused({ kind: "place_gone" })
      return brought
    },
  }
  const copied = vi.fn()
  await show(publish, projectPlace("trips"), read, copied)
  await press("Copy from a link…")
  await typeLink()
  await press("Make a copy")
  expect(document.body.textContent).toContain(refusalWords({ kind: "place_gone" }))
  expect(copied).not.toHaveBeenCalled()
  await choose("Library")
  expect(document.body.textContent).not.toContain(refusalWords({ kind: "place_gone" }))
  await press("Make a copy")
  expect(asked.map(({ from }) => from)).toMatchObject([
    { place: { channelId: "trips" } },
    { place: {} },
  ])
  expect(asked[1]?.id).not.toBe(asked[0]?.id)
  expect(copied).toHaveBeenCalledTimes(1)
  expect(where()).toBe("artifacts any null undefined")
})

it("[LIBACT-009|test|copy-place-held] keeps the place while a press may have gone through", async () => {
  const asked: { id: string; from: BringFrom }[] = []
  const publish: PublishSource = {
    ...publishing(),
    bring: async (id, from) => {
      asked.push({ id, from })
      if (asked.length === 1) throw new CloudRefused({ kind: "unanswered" })
      return brought
    },
  }
  await show(publish, projectPlace("trips"), read)
  await press("Copy from a link…")
  await typeLink()
  await press("Make a copy")
  expect(trigger()?.disabled).toBe(true)
  await press("Try again")
  expect(asked[1]).toEqual(asked[0])
  expect(where()).toBe("artifacts any trips undefined")
})

it("[LIBACT-009|test|copy-place-gone] takes another place when the chosen one is gone by the time a lost press is asked again", async () => {
  const asked: { id: string; from: BringFrom }[] = []
  const publish: PublishSource = {
    ...publishing(),
    bring: async (id, from) => {
      asked.push({ id, from })
      if (asked.length === 1) throw new CloudRefused({ kind: "unanswered" })
      if (asked.length === 2) throw new CloudRefused({ kind: "place_gone" })
      return brought
    },
  }
  await show(publish, projectPlace("trips"), read)
  await press("Copy from a link…")
  await typeLink()
  await press("Make a copy")
  await press("Try again")
  expect(document.body.textContent).toContain(refusalWords({ kind: "place_gone" }))
  await choose("Team")
  await press("Make a copy")
  expect(asked[1]).toEqual(asked[0])
  expect(asked[2]?.id).not.toBe(asked[0]?.id)
  expect(asked[2]?.from).toMatchObject({ place: { folderId: "team" } })
  expect(where()).toBe("artifacts any null team")
})

it("[LIBACT-009|test|copy-place-gone] still names a chosen folder that has gone, and no longer offers it", async () => {
  const publish = publishing()
  const team = { gatewayId: "local", folderId: "team" }
  const at = { ...libraryStart, folder: team }
  await show(publish, at, read)
  await press("Copy from a link…")
  await show(publish, at, read, () => {}, folders.slice(1))
  expect(trigger()?.textContent).toBe("Team")
  await act(async () => {
    trigger()?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    )
  })
  const items = [...document.querySelectorAll('[role="menuitemradio"]')]
  expect(items.map((each) => each.textContent)).toEqual([
    "Team",
    "Library",
    "Trips",
    "Trips › Lisbon",
  ])
  expect(items[0]?.getAttribute("aria-disabled")).toBe("true")
})

it("[LIBACT-009|test|copy-place-gone] offers the Library when the only folder has gone", async () => {
  const asked: BringFrom[] = []
  const publish: PublishSource = {
    ...publishing(),
    bring: async (_, from) => {
      asked.push(from)
      if (asked.length === 1) throw new CloudRefused({ kind: "place_gone" })
      return brought
    },
  }
  const at = {
    ...libraryStart,
    folder: { gatewayId: "local", folderId: "team" },
  }
  await show(publish, at, read, () => {}, folders.slice(0, 1), [])
  await press("Copy from a link…")
  await show(publish, at, read, () => {}, [], [])
  await typeLink()
  await press("Make a copy")
  await choose("Library")
  await press("Make a copy")
  expect(asked).toMatchObject([{ place: { folderId: "team" } }, { place: {} }])
})
