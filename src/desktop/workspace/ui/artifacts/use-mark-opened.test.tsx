// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import type { ArtifactSource } from "../../application/ports"
import type { ArtifactKey } from "../../model/artifacts"
import type { FilePart } from "../../model/transcript"
import { fakeSource, keptFilter, roomyGrid } from "../../testing"
import { useArtifact, useArtifactText, useMarkOpened } from "./use-artifact"

const { reading } = vi.hoisted(() => ({
  reading: { count: 0, read: async () => new Blob(["# Plan"]) },
}))
vi.mock("../../../../conversation", async (original) => ({
  ...(await original<typeof import("../../../../conversation")>()),
  useReadHeldFile: () => reading.read,
}))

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
})

function Shown({ sessionId, artifactId }: ArtifactKey) {
  useMarkOpened(sessionId, artifactId)
  return null
}

it("[LIBRARY-025|unit|the-focus-view-marks-each-artifact-it-shows] tells the gateway once for each artifact the focus view shows", async () => {
  const opened: ArtifactKey[] = []
  const artifacts = {
    opened: async (key: ArtifactKey) => void opened.push(key),
  } as Partial<ArtifactSource> as ArtifactSource
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    artifacts,
  })
  const show = (key: ArtifactKey) =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <Shown {...key} />
        </Provider>,
      ),
    )
  await show({ sessionId: "local:chat", artifactId: "plan" })
  await show({ sessionId: "local:chat", artifactId: "plan" })
  expect(opened).toEqual([{ sessionId: "local:chat", artifactId: "plan" }])
  await show({ sessionId: "local:chat", artifactId: "notes" })
  expect(opened.map((key) => key.artifactId)).toEqual(["plan", "notes"])
})

it("reads a document once when only the chat's own copy of it can be read", async () => {
  reading.count = 0
  reading.read = async () => {
    reading.count += 1
    return new Blob(["# Plan"])
  }
  const file = {
    kind: "file",
    artifactId: "plan",
    version: 1,
    name: "plan.md",
    digest: "d1",
    mimeType: "text/markdown",
    size: 6,
  } as FilePart
  const key = { sessionId: "local:chat", artifactId: "plan" }
  const artifacts = {
    newest: async () => Promise.reject(new Error("unavailable")),
    comments: async () => Promise.reject(new Error("unavailable")),
  } as Partial<ArtifactSource> as ArtifactSource
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    artifacts,
  })
  function Document() {
    const { version } = useArtifact(key, file)
    return useArtifactText(key, version).text ?? null
  }
  await act(async () =>
    root.render(
      <Provider store={store}>
        <Document />
      </Provider>,
    ),
  )
  await act(async () => new Promise((done) => setTimeout(done, 50)))
  expect(host.textContent).toBe("# Plan")
  expect(reading.count).toBe(1)
})
