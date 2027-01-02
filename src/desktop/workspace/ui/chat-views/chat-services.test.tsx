// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { changeFeatures } from "../../../app-mode"
import { sampleFoundServers, sampleServices } from "../../../services/testing"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { emptyTranscript, type TranscriptLease } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import { ChatServices } from "./chat-services"

let root: Root

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  root = createRoot(document.body.appendChild(document.createElement("div")))
})

afterEach(async () => {
  await act(async () => root.unmount())
  changeFeatures({ kind: "mode", mode: "simple" })
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

async function open(
  mode: "simple" | "advanced",
  lease?: TranscriptLease,
  ways = sampleTools(),
) {
  changeFeatures({ kind: "mode", mode })
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  fake.emit({
    kind: "transcript",
    transcript: { ...emptyTranscript("a"), revision: 1001, ...(lease ? { lease } : {}) },
  })
  await settle()
  const here = sampleServices([], undefined, { a: sampleFoundServers })
  const find = vi.spyOn(here, "find")
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ToolsContext value={toolChoices(ways, () => () => {})}>
          <ChatServices
            sessionId="a"
            companion={{ appId: null, view: "services" }}
            here={here}
            frame={{
              onClose: () => {},
              sidebarHidden: false,
              onSidebarHiddenChange: () => {},
              sideChat: undefined,
              container: null,
            }}
          />
        </ToolsContext>
      </Provider>,
    )
    await settle()
  })
  return find
}

const found = () => document.querySelectorAll("[data-found]").length

it("[FOUNDSERVER-009|test|looks-again] looks as soon as the page opens", async () => {
  expect(await open("advanced")).toHaveBeenCalled()
  expect(found()).toBe(2)
})

it("[FOUNDSERVER-010|test|only-own-chats-here] looks for nothing on the page of a chat that works on another machine", async () => {
  const find = await open("advanced", { state: "live", environment: "ssh" })
  expect(find).not.toHaveBeenCalled()
  expect(document.body.textContent).toContain("No services")
})

it("[FOUNDSERVER-010|test|not-in-simple] looks for nothing on a page that stays open in Simple mode", async () => {
  expect(await open("simple")).not.toHaveBeenCalled()
  expect(found()).toBe(0)
})

it("[PROJTOOLS-003|test|found-servers-of-a-tool-that-is-off] looks for nothing with Services off", async () => {
  const off = sampleTools({}, { services: "off" })
  expect(await open("advanced", undefined, off)).not.toHaveBeenCalled()
  expect(found()).toBe(0)
})
