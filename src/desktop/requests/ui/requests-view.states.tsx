import { useEffect, useState } from "react"
import { CodeBlockProvider } from "@nessa-ui/react/code-block"
import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import {
  sampleAnswer,
  sampleRequestList,
  sampleRequests,
} from "../adapters/sample-requests"
import { foundRequests } from "../application/found-requests"
import type { PortsOf, RequestsSource } from "../application/ports"
import type { Answer, NotAnswered, SendRefusal } from "../model/request"
import { RequestsView } from "./requests-view"
import { useRequestsPage } from "./use-requests-page"

export default {
  title: "Shared/API of a chat",
  about:
    "The requests in a project’s .http files beside a chat, to change, send and read the answer.",
  widths: [1280, 700, 420],
} satisfies Feature

type Shown = { readonly ports?: PortsOf; readonly writes?: boolean }

function Page({ source, ports, writes }: Shown & { source: RequestsSource }) {
  const [found] = useState(() => foundRequests(source, ports))
  const { page, did } = useRequestsPage({
    source: found,
    sessionId: "chat",
    project: "default",
    isWorking: false,
    servicesAt: undefined,
  })
  const isListed = page.found !== undefined
  useEffect(() => {
    if (writes && isListed) did({ did: "write_own" })
  }, [writes, isListed, did])
  const dark = document.documentElement.classList.contains("dark")
  return (
    <CodeBlockProvider mode={dark ? "dark" : "light"}>
      <RequestsView page={page} did={did} />
    </CodeBlockProvider>
  )
}

const from = (source: RequestsSource, shown: Shown = {}): State => ({
  render: () => (
    <div
      style={{
        height: 720,
        display: "flex",
        flexDirection: "column",
        background: "var(--card)",
      }}
    >
      <div className="artifact-toolbar" style={{ height: 56, flex: "none" }}>
        <span className="artifact-toolbar-title">API</span>
      </div>
      <Page source={source} {...shown} />
    </div>
  ),
})

const never = () => new Promise<never>(() => {})
const all = sampleRequests()
const but = (change: Partial<RequestsSource>) => from({ ...all, ...change })

const pressing = (state: State, ...selectors: readonly string[]): State => ({
  ...state,
  play: async ({ find }: PlayContext) => {
    for (const selector of selectors) ((await find(selector)) as HTMLElement).click()
  },
})
const SEND = ".requests-send"
const answered = (answer: Answer) =>
  pressing(but({ send: async () => ({ ok: true, value: answer }) }), SEND)
const refused = (why: SendRefusal, mayHaveArrived = false) => {
  const not: NotAnswered = { why, mayHaveArrived }
  return pressing(but({ send: async () => ({ ok: false, why: not }) }), SEND)
}
const only = (...names: readonly string[]) =>
  sampleRequests(
    sampleRequestList.filter(({ listed }) => names.includes(listed.name ?? "")),
  )

export const ToSend = from(all)
export const Answered = pressing(from(all), SEND)
export const Headers = pressing(
  from(all),
  SEND,
  '.requests-status [data-slot="segmented-control-option"]:last-of-type',
)
export const Refused = pressing(from(only("Change the address")), SEND)
export const ServerError = answered(
  sampleAnswer(500, '{"error":"TypeError"}', { milliseconds: 1420 }),
)
export const Moved = answered(sampleAnswer(302, ""))
export const PlainText = answered(sampleAnswer(200, "pong\n".repeat(80)))
export const Bytes = answered({
  ...sampleAnswer(200, ""),
  body: new Uint8Array([0, 255, 1]),
  size: 48_120,
  headers: [{ name: "content-type", value: "image/png" }],
})
export const Stream = answered({
  ...sampleAnswer(200, ""),
  isCut: true,
  headers: [{ name: "content-type", value: "text/event-stream" }],
})
export const CutOff = answered(
  sampleAnswer(200, "x".repeat(4000), { size: 4 * 1024 * 1024, isCut: true }),
)
export const Sending = pressing(but({ send: never }), SEND)
export const NothingThere = refused("nothing_there")
export const BrokeOff = refused("nothing_there", true)
export const TooLate = refused("too_late", true)
export const LeftToFillIn = from(only("Replace a product"))
export const Elsewhere = from(only("Live prices"))
export const NewRequest = from(all, { writes: true })
export const OnlyAServer = from(sampleRequests([]), { ports: async () => [4000] })
export const Looking = but({ find: never })
export const Reading = but({ read: never })
export const TooLarge = but({ read: async () => ({ ok: false, why: "too_large" }) })
export const None = from(sampleRequests([]))
export const NotFound = but({ find: async () => ({ ok: false, why: "unanswered" }) })
export const FileChanged = but({
  read: async (chat, id) => {
    const read = await all.read(chat, id)
    return read.ok ? { ok: true, value: { ...read.value, mark: "2" } } : read
  },
})
