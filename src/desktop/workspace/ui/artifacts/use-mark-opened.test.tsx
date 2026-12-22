// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import type { ArtifactSource } from "../../application/ports"
import { artifactIn, type ArtifactKey } from "../../model/artifacts"
import { fakeSource, keptFilter, roomyGrid } from "../../testing"
import { useArtifactKey, useMarkOpened } from "./use-artifact"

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

function Shown({ gatewayId, sessionId, artifactId }: ArtifactKey) {
  useMarkOpened(useArtifactKey({ gatewayId, sessionId, artifactId }))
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
  await show(artifactIn("local:chat", "plan"))
  await show(artifactIn("local:chat", "plan"))
  expect(opened).toEqual([artifactIn("local:chat", "plan")])
  await show(artifactIn("local:chat", "notes"))
  expect(opened.map((key) => key.artifactId)).toEqual(["plan", "notes"])
})
