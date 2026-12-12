// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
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

const roots: Root[] = []

afterEach(() => {
  act(() => roots.splice(0).forEach((root) => root.unmount()))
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
      <DropdownMenu open modal={false}>
        <DropdownMenuTrigger>Menu</DropdownMenuTrigger>
        <DropdownMenuContent>{menu}</DropdownMenuContent>
      </DropdownMenu>
      {dialogs}
    </>
  )
}

async function deleteWith(
  unpublish: PublishedOutputs["unpublish"],
  toasts: ReturnType<typeof createToasts>,
) {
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
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  await act(async () =>
    root.render(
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
}

it("[TOAST-004|test|output-delete-fails] a delete that fails closes its dialog and raises a failure toast", async () => {
  const unpublish = vi
    .fn<PublishedOutputs["unpublish"]>()
    .mockRejectedValue(new Error("attachment_cleanup_unavailable"))
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  await deleteWith(unpublish, toasts)
  expect(unpublish).toHaveBeenCalledOnce()
  expect(document.querySelector("[data-delete-output]")).toBeNull()
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    { key: "output:delete:a:report.html", title: "Couldn’t delete report.html" },
  ])
})

it("[TOAST-004|test|output-delete-succeeds] a delete that goes through closes the card its earlier failure raised", async () => {
  const unpublish = vi.fn<PublishedOutputs["unpublish"]>().mockResolvedValue(undefined)
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  toasts.raise({ key: "output:delete:a:report.html", title: "Couldn’t delete report.html" })
  toasts.raise({ key: "output:delete:b:report.html", title: "Couldn’t delete report.html" })
  await deleteWith(unpublish, toasts)
  expect(unpublish).toHaveBeenCalledOnce()
  expect(toasts.state().toasts.map((toast) => toast.key)).toEqual([
    "output:delete:b:report.html",
  ])
})
