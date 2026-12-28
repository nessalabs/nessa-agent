// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it } from "vitest"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { testStore } from "../../workspace/testing"
import { useChatOfRow } from "./use-chat-of-row"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

function Chat({ gatewayId, chat }: { gatewayId: string; chat?: string }) {
  return useChatOfRow()({ gatewayId, conversationId: chat }) ?? "none"
}

it("[CHATMOVE-009] names the one chat of a file its box holds", () => {
  const store = testStore()
  const host = document.createElement("div")
  const root = createRoot(host)
  const told = (gatewayId: string, chat?: string) => {
    act(() =>
      root.render(
        <Provider store={store}>
          <Chat gatewayId={gatewayId} chat={chat} />
        </Provider>,
      ),
    )
    return host.textContent
  }
  const cloudBox = { boxId: "box-1", cloud: "boat" as const }
  store.dispatch(
    workspaceActions.gatewaysUpdated({
      gateways: [
        {
          gatewayId: "gw-box",
          label: "Box",
          url: "",
          isLocal: false,
          updatedAtMs: 0,
          status: "connected",
          cloudBox,
        },
      ],
    }),
  )
  const place = { sessionId: "a", work: "there", boxId: "box-1" } as const
  store.dispatch(
    workspaceActions.chatPlacesHeard({
      places: [{ ...place, trouble: null, told: null }],
    }),
  )
  expect(told("gw-box", "a")).toBe("a")
  expect(told("gw-box", "b")).toBe(qualifyEntityId("gw-box", "b"))
  expect(told("gw-box")).toBe("none")
  act(() => root.unmount())
})
