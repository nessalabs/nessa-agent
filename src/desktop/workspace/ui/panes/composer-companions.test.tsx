// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { sampleDatabases } from "../../../databases/adapters/sample-databases"
import { DatabasesProvider } from "../../../databases/ui/databases-context"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { emptyTranscript, type TranscriptLease } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { ComposerCompanions } from "./composer-companions"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  changeFeatures({ kind: "mode", mode: "simple" })
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

async function shown(lease?: TranscriptLease) {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await store.dispatch(openSession({ sessionId: "a" }))
  source.emit({
    kind: "transcript",
    transcript: { ...emptyTranscript("a"), revision: 100, ...(lease ? { lease } : {}) },
  })
  await settle()
  const databases = sampleDatabases()
  const ask = vi.spyOn(databases, "ask")
  await act(async () => {
    root.render(
      <Provider store={store}>
        <DatabasesProvider value={databases}>
          <ComposerCompanions sessionId="a" />
        </DatabasesProvider>
      </Provider>,
    )
    await settle()
  })
  return ask
}

const button = () => place.querySelector('[data-companion="/database"]')

it("[DATABASE-009|test|not-in-simple] has the button in Advanced mode, and asks nothing in Simple mode", async () => {
  const ask = await shown()
  expect(button()).toBeNull()
  expect(ask).not.toHaveBeenCalled()
  await act(async () => {
    changeFeatures({ kind: "mode", mode: "advanced" })
    await settle()
  })
  await vi.waitFor(() => expect(button()).not.toBeNull())
  await act(async () => changeFeatures({ kind: "mode", mode: "simple" }))
  expect(button()).toBeNull()
})

it("[DATABASE-009|test|only-own-chats-here] has none, and asks nothing, for a chat that works on another machine", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const ask = await shown({ state: "live", environment: "ssh" })
  expect(button()).toBeNull()
  expect(ask).not.toHaveBeenCalled()
})
