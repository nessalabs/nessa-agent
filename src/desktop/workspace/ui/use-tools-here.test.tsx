// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, onTestFinished, vi } from "vitest"
import { changeFeatures } from "../../app-mode"
import { sampleTools } from "../../tools/adapters/sample-tools"
import { toolChoices } from "../../tools/application/tool-choices"
import { ToolsContext } from "../../tools/ui/tools-context"
import { loadWorkspace } from "../adapters/store/commands"
import { qualifyEntityId } from "../model/gateway-id"
import { fakeSource, summary, testIndex, testStore } from "../testing"
import { useToolWay } from "./use-tools-here"

it("[PROJTOOLS-001|test|a-chat-on-another-computer] follows the computer the chat runs on", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  changeFeatures({ kind: "mode", mode: "advanced" })
  const root = createRoot(document.body.appendChild(document.createElement("div")))
  onTestFinished(async () => {
    await act(async () => root.unmount())
    changeFeatures({ kind: "mode", mode: "simple" })
    document.body.replaceChildren()
    vi.unstubAllGlobals()
  })
  const index = testIndex()
  const away = qualifyEntityId("box", "away")
  const moved = qualifyEntityId("box", "moved")
  const on = { local: "desktop", box: qualifyEntityId("box", "there") }
  const store = testStore(
    fakeSource({
      ...index,
      channels: index.channels.map((each) =>
        each.id === "desktop" ? { ...each, places: { home: "desktop", on } } : each,
      ),
      sessions: [
        summary("here", "desktop", 1),
        summary(away, "desktop", 2, "idle", { gatewayId: "box" }),
        summary(moved, "gateway", 3, "idle", { gatewayId: "box" }),
      ],
    }),
  )
  await store.dispatch(loadWorkspace())
  const choices = toolChoices(sampleTools(), () => () => {})
  await choices.at("local", "desktop").choose("keys", "off")
  await choices.at("local", "gateway").choose("keys", "off")
  await choices.at("box", "there").choose("keys", "always")
  const Way = ({ chat }: { chat: string }) => <p>{useToolWay(chat, "keys")}</p>
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ToolsContext value={choices}>
          <Way chat="here" />
          <Way chat={away} />
          <Way chat={moved} />
        </ToolsContext>
      </Provider>,
    ),
  )
  const shown = () => [...document.querySelectorAll("p")].map((each) => each.textContent)
  await vi.waitFor(() => expect(shown()).toEqual(["off", "always", "helps"]))
})
