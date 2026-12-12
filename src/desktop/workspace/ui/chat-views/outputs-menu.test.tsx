// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, expect, it, vi } from "vitest"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@nessa-ui/react/dropdown-menu"
import { makeDesktopStore } from "../../../store"
import { createToasts, ToastsProvider, type Failure } from "../../../toasts"
import { createQuestionFlights } from "../../application/question-flights"
import type { PublishedOutputs } from "../../application/ports"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { fakeSource, keptFilter, roomyGrid, settle } from "../../testing"
import type { FilePart } from "../../model/transcript"
import { useOutputsMenu } from "./outputs-menu"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => {
  document.body.replaceChildren()
})

const file: FilePart = {
  kind: "file",
  artifactId: "ab".repeat(16),
  version: 1,
  name: "report.html",
  digest: "sha256:" + "a".repeat(64),
  mimeType: "text/html",
  size: 12,
}

function Menu() {
  const { menu, dialogs } = useOutputsMenu({ sessionId: "a", file })
  return (
    <>
      <DropdownMenu defaultOpen modal={false}>
        <DropdownMenuTrigger>Menu</DropdownMenuTrigger>
        <DropdownMenuContent>{menu}</DropdownMenuContent>
      </DropdownMenu>
      {dialogs}
    </>
  )
}

it("[TOAST-004|test|output-delete-fails] a delete that fails closes its dialog and raises a failure toast", async () => {
  const unpublish = vi
    .fn<PublishedOutputs["unpublish"]>()
    .mockRejectedValue(new Error("attachment_cleanup_unavailable"))
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    outputs: { unpublish },
  })
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  const host = document.createElement("div")
  document.body.append(host)
  await act(async () =>
    createRoot(host).render(
      <Provider store={store}>
        <ToastsProvider toasts={toasts}>
          <Menu />
        </ToastsProvider>
      </Provider>,
    ),
  )
  await act(async () =>
    document.querySelector<HTMLElement>("[data-output-action='delete']")?.click(),
  )
  await act(async () =>
    document.querySelector<HTMLElement>("[data-delete-output-action='confirm']")?.click(),
  )
  await act(async () => settle())
  expect(unpublish).toHaveBeenCalledOnce()
  expect(document.querySelector("[data-delete-output]")).toBeNull()
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    { key: "output:delete:report.html", title: "Couldn’t delete report.html" },
  ])
})
