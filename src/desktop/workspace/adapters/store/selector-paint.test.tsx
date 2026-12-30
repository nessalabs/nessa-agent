// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider, shallowEqual } from "react-redux"
import { beforeEach, expect, it } from "vitest"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { focusPane, loadWorkspace, openBeside, setComposerText } from "./commands"
import { issuesActions } from "../../../issues/adapters/store/issues-store"
import { useWorkspaceSelector } from "./hooks"
import { selectColumnCount, selectComposerDraft, selectFocusedPaneKey } from "./selectors"
import { controlledAnimationFrames, testStore } from "../../testing"

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
})

async function shown() {
  const store = testStore()
  await act(async () => {
    await store.dispatch(loadWorkspace())
  })
  const frames = controlledAnimationFrames()
  const host = document.createElement("div")
  const root = createRoot(host)
  let textReads = 0
  function Text() {
    const text = useWorkspaceSelector((state) => {
      textReads += 1
      return selectComposerDraft(state, "a")?.text ?? ""
    })
    return <p data-text={text} />
  }
  function Columns() {
    const columns = useWorkspaceSelector(selectColumnCount)
    const focused = useWorkspaceSelector(selectFocusedPaneKey)
    useWorkspaceSelector((state) => ({ columns: selectColumnCount(state) }), shallowEqual)
    return <p data-columns={columns} data-focused={focused ?? ""} />
  }
  await act(async () => {
    root.render(
      <Provider store={store}>
        <Text />
        <Columns />
      </Provider>,
    )
  })
  return {
    store,
    frames,
    host,
    textReads: () => textReads,
    unmount: () => act(() => root.unmount()),
  }
}

it("paints a changed field in the turn, and does not call a selector whose fields stayed", async () => {
  const { store, frames, host, textReads, unmount } = await shown()
  const text = () => host.querySelector("[data-text]")
  const columns = () => host.querySelector("[data-columns]")
  await act(async () => {
    store.dispatch(setComposerText({ sessionId: "a", text: "kept" }))
  })
  expect(text()?.getAttribute("data-text")).toBe("kept")

  const before = textReads()
  const count = columns()?.getAttribute("data-columns")
  await act(async () => {
    store.dispatch(openBeside({ sessionId: "c" }))
  })
  expect(textReads()).toBe(before)
  expect(columns()?.getAttribute("data-columns")).toBe(count)
  await act(() => frames.runFrame())
  expect(columns()?.getAttribute("data-columns")).not.toBe(count)

  const layout = store.getState().workspace.panes
  const other = layout
    ? panesOf(layout).find(
        (pane) => String(pane.key) !== columns()?.getAttribute("data-focused"),
      )
    : undefined
  expect(other).toBeTruthy()
  await act(async () => {
    if (other) store.dispatch(focusPane({ pane: other.key }))
  })
  expect(columns()?.getAttribute("data-focused")).toBe(String(other?.key))

  await unmount()
  frames.restore()
})

it("hears a change outside the workspace, also in a selector that reads both", async () => {
  const { store, frames, unmount } = await shown()
  const host = document.createElement("div")
  const root = createRoot(host)
  function Both() {
    const both = useWorkspaceSelector(
      (state) => `${state.workspace.status} ${state.issues.places.shown.kind}`,
    )
    return <p>{both}</p>
  }
  await act(async () =>
    root.render(
      <Provider store={store}>
        <Both />
      </Provider>,
    ),
  )
  expect(host.textContent).toBe("ready all")
  await act(async () => {
    store.dispatch(issuesActions.projectsListShown())
  })
  expect(host.textContent).toBe("ready projects")
  await act(async () => root.unmount())
  await unmount()
  frames.restore()
})
