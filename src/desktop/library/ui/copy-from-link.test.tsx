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
import type { PublishSource } from "../../publish"
import { libraryStart, stepLibraryPlace, type LibraryPlace } from "../model/library-place"
import type { Part } from "../model/library-where"
import type { PageLink } from "../../publish/model/page"
import { useCopyFromLink } from "./copy-from-link"

const appUrl = "https://sprint-board-sam.nessa.page"
const read: Part<PageLink> = new Map()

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
}: {
  place: LibraryPlace
  pages: Part<PageLink>
  copied: () => void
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
  const { making, box, add } = useCopyFromLink({ place: at, go, places }, copied)
  return (
    <>
      <button ref={add}>New</button>
      <output>{`${at.tab} ${at.where}`}</output>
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
  copied = () => {},
) =>
  act(async () =>
    root.render(
      <CloudProvider sources={{ publish }} newId={() => `press-${(ids += 1)}`}>
        <Page
          key={JSON.stringify([place, pages])}
          place={place}
          pages={pages}
          copied={copied}
        />
      </CloudProvider>,
    ),
  )

it("[LIBACT-009|test|only-where-it-lands] offers a copy only where the copy will be listed and pages can be read", async () => {
  const publish = publishing()
  const offered = async (place: LibraryPlace, pages: Part<PageLink>) => {
    await show(publish, place, pages)
    return button("Copy from a link…") !== undefined
  }
  expect(await offered(libraryStart, read)).toBe(true)
  expect(await offered(libraryStart, "absent")).toBe(false)
  expect(await offered(libraryStart, undefined)).toBe(false)
  expect(await offered({ ...libraryStart, project: "nessa" }, read)).toBe(false)
  const inFolder = { ...libraryStart, folder: { gatewayId: "local", folderId: "trips" } }
  expect(await offered(inFolder, read)).toBe(false)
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
  await press("Make a copy")
  expect(copied).toHaveBeenCalledTimes(1)
  expect(document.querySelector("output")?.textContent).toBe("artifacts any")
  expect(document.querySelector('input[aria-label="Link to the app"]')).toBeNull()
  expect(document.activeElement).toBe(button("New"))
})
