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
import { fakeSource, keptFilter, roomyGrid, settle, silentChatActs } from "../../testing"
import type { FilePart } from "../../model/transcript"
import { AppNotPlacedError } from "../../../installed-apps/adapters/installed-apps-gateway"
import { DropdownMenuItems } from "../../../ui/menu"
import { useOutputsMenu } from "./outputs-menu"

const held = vi.hoisted(() => ({
  read: undefined as
    | undefined
    | ((
        file: unknown,
        signal: AbortSignal,
      ) => Promise<{ arrayBuffer(): Promise<ArrayBuffer> }>),
  open: vi.fn<(file: unknown) => Promise<void>>(),
  install: undefined as undefined | ((id: string, body: string) => Promise<unknown>),
}))

vi.mock("../../../../conversation", async (actual) => ({
  ...(await actual<object>()),
  useReadHeldFile: () => held.read,
}))
vi.mock("../../../../host", async (actual) => ({
  ...(await actual<object>()),
  openOutputWindow: (file: unknown) => held.open(file),
}))
vi.mock("../../../installed-apps/ui/use-install-page", async (actual) => ({
  ...(await actual<object>()),
  useInstallPage: () => held.install,
}))

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const roots: Root[] = []

const unmountAll = () => {
  act(() => roots.splice(0).forEach((root) => root.unmount()))
  document.body.replaceChildren()
}

afterEach(() => {
  held.read = undefined
  held.install = undefined
  held.open.mockReset()
  unmountAll()
})

const file: FilePart = {
  kind: "file",
  artifactId: "ab".repeat(16),
  version: 1,
  name: "report.html",
  digest: "sha256:" + "a".repeat(64),
  mediaType: "text/html",
  size: 12,
}

function Menu() {
  const { menu, dialogs } = useOutputsMenu({ gatewayId: "local", sessionId: "a", file })
  return (
    <>
      <DropdownMenu open modal={false}>
        <DropdownMenuTrigger>Menu</DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuItems>{menu}</DropdownMenuItems>
        </DropdownMenuContent>
      </DropdownMenu>
      {dialogs}
    </>
  )
}

async function chooseWith(
  action: string,
  remove: PublishedOutputs["delete"],
  toasts: ReturnType<typeof createToasts>,
) {
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    outputs: { delete: remove },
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
    document.querySelector<HTMLElement>(`[data-output-action='${action}']`)?.click(),
  )
  if (action === "delete")
    await act(async () =>
      document
        .querySelector<HTMLElement>("[data-delete-output-action='confirm']")
        ?.click(),
    )
  await act(async () => settle())
}

const deleteWith = (
  remove: PublishedOutputs["delete"],
  toasts: ReturnType<typeof createToasts>,
) => chooseWith("delete", remove, toasts)

const quiet = () => createToasts({ now: () => 0, after: () => () => {} })
const kept = () => vi.fn<PublishedOutputs["delete"]>()
const bytes = async () => ({ arrayBuffer: async () => new ArrayBuffer(2) })

it("[TOAST-004|test|output-delete-fails] a delete that fails closes its dialog and raises a failure toast", async () => {
  const remove = vi
    .fn<PublishedOutputs["delete"]>()
    .mockRejectedValue(new Error("attachment_cleanup_unavailable"))
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  await deleteWith(remove, toasts)
  expect(remove).toHaveBeenCalledOnce()
  expect(document.querySelector("[data-delete-output]")).toBeNull()
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    {
      key: `output:delete:local:${file.artifactId}`,
      title: "Couldn’t delete report.html",
    },
  ])
})

it("[TOAST-004|test|output-delete-succeeds] a delete that goes through closes the card its earlier failure raised", async () => {
  const remove = vi.fn<PublishedOutputs["delete"]>().mockResolvedValue(undefined)
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  toasts.raise({
    key: `output:delete:local:${file.artifactId}`,
    title: "Couldn’t delete report.html",
  })
  toasts.raise({
    key: `output:delete:other:${file.artifactId}`,
    title: "Couldn’t delete report.html",
  })
  await deleteWith(remove, toasts)
  expect(remove).toHaveBeenCalledOnce()
  expect(toasts.state().toasts.map((toast) => toast.key)).toEqual([
    `output:delete:other:${file.artifactId}`,
  ])
})

it("[TOAST-004|test|output-open-window-fails] a window that doesn’t open raises a toast, and one that then opens closes it", async () => {
  held.read = bytes
  held.open.mockRejectedValueOnce(new Error("no window"))
  const toasts = quiet()
  await chooseWith("openWindow", kept(), toasts)
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    {
      key: `output:openWindow:local:${file.artifactId}`,
      title: "Couldn’t open a window",
    },
  ])
  unmountAll()
  held.open.mockResolvedValueOnce(undefined)
  await chooseWith("openWindow", kept(), toasts)
  expect(held.open).toHaveBeenCalledTimes(2)
  expect(toasts.state().toasts).toEqual([])
})

it("[TOAST-004|test|output-install-fails] an install only this computer could not finish is not said to have failed", async () => {
  held.read = bytes
  held.install = () => Promise.reject(new AppNotPlacedError("notes", new Error("disk")))
  const toasts = quiet()
  await chooseWith("installApp", kept(), toasts)
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    {
      title: "Couldn’t finish setting up this page",
      body: "Notes is installed, but this computer couldn’t finish setting it up. Open it from Settings › Plugins to try again.",
    },
  ])
})

it("[TOAST-004|test|output-install-fails] an install that is refused raises a toast, and one that then goes through closes it", async () => {
  held.read = bytes
  const install = vi
    .fn<(id: string, body: string) => Promise<unknown>>()
    .mockRejectedValueOnce(new Error("refused"))
    .mockResolvedValueOnce(undefined)
  held.install = install
  const toasts = quiet()
  await chooseWith("installApp", kept(), toasts)
  expect(toasts.state().toasts).toMatchObject<Partial<Failure>[]>([
    {
      key: `output:installApp:local:${file.artifactId}`,
      title: "Couldn’t install this page",
    },
  ])
  unmountAll()
  await chooseWith("installApp", kept(), toasts)
  expect(install).toHaveBeenCalledTimes(2)
  expect(toasts.state().toasts).toEqual([])
})
