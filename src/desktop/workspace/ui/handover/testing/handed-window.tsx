import { act, type ReactNode } from "react"
import type { Root } from "react-dom/client"
import { Provider } from "react-redux"
import { vi } from "vitest"
import { ClockProvider } from "../../../../../clock"
import { makeDesktopStore } from "../../../../store"
import type { Handovers } from "../../../application/ports"
import { createQuestionFlights } from "../../../application/question-flights"
import { loadWorkspace } from "../../../adapters/store/commands"
import { workspaceActions } from "../../../adapters/store/slice"
import type { Handover } from "../../../model/handover"
import { fakeSource, keptFilter, roomyGrid, testIndex } from "../../../testing"

export async function handedWindow(
  root: Root,
  view: (sessionId: string) => ReactNode,
  index = testIndex(),
) {
  const sessionId = index.sessions[0]?.id
  if (!sessionId) throw new Error("no chat in the test index")
  const start = vi.fn<Handovers["start"]>(async () => null)
  const end = vi.fn<Handovers["end"]>(async () => null)
  const accept = vi.fn<Handovers["accept"]>(async () => ({
    sessionId: null,
    stays: "That agent isn’t set up on this computer",
  }))
  const decline = vi.fn<Handovers["decline"]>(async () => null)
  const look = vi.fn(async () => {})
  const read = vi.fn<Handovers["read"]>(async () => [])
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(index),
    now: () => 60_000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: { failed: () => {}, asked: () => {} },
    handovers: {
      current: () => [],
      read,
      subscribe: () => () => {},
      asks: { look, follow: () => () => {} },
      start,
      end,
      accept,
      decline,
    },
  })
  await store.dispatch(loadWorkspace())
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 60_000} elapsed={() => 0}>
          {view(sessionId)}
        </ClockProvider>
      </Provider>,
    ),
  )
  const hear = (heard: Partial<Handover>) =>
    act(async () => {
      store.dispatch(
        workspaceActions.handoversHeard({
          handovers: [
            {
              sessionId,
              side: "given",
              stage: "asked",
              username: "alex",
              trouble: null,
              told: null,
              ...heard,
            },
          ],
        }),
      )
    })
  return { store, sessionId, start, end, accept, decline, look, read, hear }
}
