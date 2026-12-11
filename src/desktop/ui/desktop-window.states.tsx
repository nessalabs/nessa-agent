import { matrix, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { Provider } from "react-redux"
import { ClockProvider } from "../../clock"
import { loadWorkspace } from "../workspace"
import {
  archiveSession,
  deleteSession,
  forkSession,
  openSession,
  pinSession,
  renameSession,
  sendMessage,
  stopTurn,
} from "../workspace/adapters/store/commands"
import type { WorkspaceFailureReason } from "../workspace/model/failure"
import { emptyTranscript } from "../workspace/model/transcript"
import { fakeSource, settle, testStore, type FakeSource } from "../workspace/testing"
import {
  failureReasons,
  indexRefusedReasons,
  startupScreenReasons,
} from "../lightbox/reasons"
import { DesktopWindow } from "./desktop-window"

export default {
  title: "Window/On a failing gateway",
  about:
    "The real window on a fake gateway that refuses or holds what it is asked: every failure a person can meet.",
  widths: [1280],
  timeout: 30_000,
} satisfies Feature

type Arrange = (source: FakeSource) => void
type Store = ReturnType<typeof testStore>
type Then = (store: Store) => void

function Window({ arrange, then }: { arrange: Arrange; then?: Then }) {
  const [store, setStore] = useState<Store>()
  useEffect(() => {
    let gone = false
    void (async () => {
      const source = fakeSource()
      for (const id of ["a", "b", "c", "d"])
        source.transcripts.set(id, { ...emptyTranscript(id), revision: 1 })
      arrange(source)
      const made = testStore(source)
      void made.dispatch(loadWorkspace())
      await settle()
      then?.(made)
      await settle()
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [arrange, then])
  if (!store) return null
  return (
    <div
      style={{
        position: "relative",
        height: 760,
        overflow: "hidden",
        contain: "layout paint",
      }}
    >
      <Provider store={store}>
        <ClockProvider now={() => 1_700_000_000_000} elapsed={() => 0}>
          <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
        </ClockProvider>
      </Provider>
    </div>
  )
}

const refusingIndex = Object.fromEntries(
  failureReasons.map((reason): [WorkspaceFailureReason, Arrange] => [
    reason,
    (source) => source.refuse("index", reason),
  ]),
) as Record<WorkspaceFailureReason, Arrange>

export const StartupScreen = matrix(
  { reason: startupScreenReasons },
  ({ reason }) => <Window arrange={refusingIndex[reason]} />,
  { tags: ["error"], name: "Startup screen" },
)

export const IndexRefused = matrix(
  { reason: indexRefusedReasons },
  ({ reason }) => <Window arrange={refusingIndex[reason]} />,
  { tags: ["error"], name: "Index refused" },
)

const holdIndex: Arrange = (source) => source.hold("index")
const loaded: Arrange = () => {}
const transcriptRefused: Arrange = (source) => source.refuse("transcript", "unavailable")
const sessionGone: Arrange = (source) => source.refuse("transcript", "unknown-session")

const sendRefused: Arrange = (source) => source.refuse("send", "unavailable")
const sendHeld: Arrange = (source) => source.hold("send")

const send: Then = (store) => {
  void store.dispatch(
    sendMessage({ sessionId: "c", text: "Run the tests again", initiator: "person" }),
  )
  store.dispatch(openSession({ sessionId: "c" }))
}

export const Loading = { render: () => <Window arrange={holdIndex} />, tags: ["loading"] }
export const Loaded = {
  render: () => <Window arrange={loaded} />,
  play: ({ find }: PlayContext) => find(".workspace-window").then(() => {}),
}
export const ChatCouldNotLoad = {
  render: () => <Window arrange={transcriptRefused} />,
  tags: ["error"],
}
export const ChatNoLongerThere = {
  render: () => <Window arrange={sessionGone} />,
  tags: ["error"],
}
export const SendFailed = {
  render: () => <Window arrange={sendRefused} then={send} />,
  tags: ["error"],
}
export const Sending = {
  render: () => <Window arrange={sendHeld} then={send} />,
  tags: ["loading"],
}
export const EmptyChannel = {
  render: () => <Window arrange={loaded} />,
  play: async ({ find, press }: PlayContext) => {
    await find(".workspace-window")
    await press(/^empty$/)
  },
  tags: ["empty"],
}

const person = { initiator: "person" } as const

const actions = {
  Stop: {
    method: "stop",
    run: (store: Store) => store.dispatch(stopTurn({ sessionId: "a", ...person })),
  },
  Pin: {
    method: "setPinned",
    run: (store: Store) =>
      store.dispatch(pinSession({ sessionId: "a", pinned: true, ...person })),
  },
  Archive: {
    method: "archive",
    run: (store: Store) => store.dispatch(archiveSession({ sessionId: "a", ...person })),
  },
  Rename: {
    method: "rename",
    run: (store: Store) =>
      store.dispatch(renameSession({ sessionId: "a", title: "Renamed", ...person })),
  },
  Fork: {
    method: "fork",
    run: (store: Store) => store.dispatch(forkSession({ sessionId: "a", ...person })),
  },
  Delete: {
    method: "delete",
    run: (store: Store) => store.dispatch(deleteSession({ sessionId: "a", ...person })),
  },
} as const

type Action = keyof typeof actions

const refusedAction: Record<string, { arrange: Arrange; then: Then }> =
  Object.fromEntries(
    (Object.keys(actions) as Action[]).map((action) => [
      action,
      {
        arrange: ((source) =>
          source.refuse(actions[action].method, "unavailable")) satisfies Arrange,
        then: ((store) => void actions[action].run(store)) satisfies Then,
      },
    ]),
  )

export const ActionRefused = matrix(
  { action: Object.keys(actions) as Action[] },
  ({ action }) => {
    const { arrange, then } = refusedAction[action]
    return <Window arrange={arrange} then={then} />
  },
  { tags: ["error"], name: "Action refused" },
)
