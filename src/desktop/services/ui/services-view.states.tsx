import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import type { ServicesSource } from "../application/ports"
import type { FoundServer } from "../model/found-server"
import type { Service } from "../model/service"
import { sampleFoundServers, sampleServices, sampleServicesList } from "../testing"
import { ServicesView } from "./services-view"

export default {
  title: "Shared/Services",
  about:
    "The servers a chat's agent started: running, stopped, failed, their logs, a list that can't be read, and the servers something else started in its folder.",
  widths: [1280, 700, 420],
} satisfies Feature

const never = () => new Promise<never>(() => {})

function showing(
  services?: readonly Service[],
  changed: Partial<ServicesSource> = {},
  log?: string,
  looks = false,
): State {
  const source = { ...sampleServices(services, log), ...changed }
  return {
    render: () => (
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <ClipboardProvider write={async () => {}}>
          <div style={{ height: 720, display: "flex", flexDirection: "column" }}>
            <div className="artifact-toolbar" style={{ height: 56, flex: "none" }}>
              <span className="artifact-toolbar-title">Services</span>
            </div>
            <ServicesView
              source={source}
              sessionId="chat"
              at="1"
              looks={looks}
              onQuote={() => {}}
            />
          </div>
        </ClipboardProvider>
      </ClockProvider>
    ),
  }
}

const opened = (state: State): State => ({
  ...state,
  play: async ({ find }: PlayContext) => {
    const open = await find(".service-open")
    ;(open as HTMLElement).click()
    await find(".service-log pre")
  },
})

const [api, shop, worker] = sampleServicesList as [Service, Service, Service]
const long: Service = {
  ...shop,
  serviceId: "long",
  name: "Storefront preview for the winter campaign on the second worktree",
  command:
    "pnpm --filter @acme/storefront-preview dev --host 127.0.0.1 --port 65535 --open=false --config ./config/preview.ts",
  port: 65535,
}

export const Several = showing()
export const One = showing([shop])
export const Log = opened(showing())
export const EachState = showing([
  api,
  worker,
  { ...shop, serviceId: "a", name: "Starting", state: "starting" },
  { ...shop, serviceId: "b", name: "Not answering yet", state: "running" },
  { ...shop, serviceId: "c", name: "Stopping", state: "stopping" },
  { ...shop, serviceId: "d", name: "Did not stop", state: "still_running" },
  { ...shop, serviceId: "e", name: "Ended", state: "ended", leftOver: true },
  { ...shop, serviceId: "f", name: "Failed", state: "failed" },
  { ...shop, serviceId: "g", name: "Stopped", state: "stopped" },
])
export const NothingRuns = showing(
  sampleServicesList.map((each) => ({ ...each, state: "stopped" as const })),
)
export const FailedLog = opened(
  showing(
    [{ ...api, state: "ended" }, shop],
    {},
    [
      "> api@0.4.0 dev:api",
      "Error: connect ECONNREFUSED 127.0.0.1:5432",
      "    at TCPConnectWrap.afterConnect [as oncomplete] (node:net:1637:16)",
      "Exit 1",
    ].join("\n"),
  ),
)
export const Longest = opened(
  showing([long, shop], {}, `${"https://localhost:65535/".repeat(20)}\n`.repeat(30)),
)
export const EmptyLog = opened(showing([worker], {}, ""))
export const CutLog = opened(
  showing([shop], {
    log: async () => ({
      ok: true,
      value: { run: 2, text: "GET / 200 in 41ms", cut: true },
    }),
  }),
)
export const LogNotRead = opened(
  showing([shop], { log: async () => ({ ok: false, why: "unanswered" }) }),
)
export const Refused: State = {
  ...showing([{ ...shop, state: "stopped" }, api], {
    act: async () => ({ ok: false, why: "port_taken" }),
  }),
  play: async ({ find }: PlayContext) => {
    ;((await find(".service-act")) as HTMLElement).click()
    await find("[data-refused]")
  },
}
export const None = showing([])
export const Looking = showing(undefined, { list: never })
export const NotRead = showing(undefined, {
  list: async () => ({ ok: false, why: "unanswered" }),
})
export const NotAllowed = showing(undefined, {
  list: async () => ({ ok: false, why: "denied" }),
})

const finding = (
  find: ServicesSource["find"],
  own: readonly Service[] = sampleServicesList,
) => showing(own, { find }, undefined, true)
const finds =
  (items: readonly FoundServer[], hasMore = false) =>
  async () =>
    ({ ok: true, value: { items, hasMore } }) as const

export const Others = finding(finds(sampleFoundServers.items))
export const OnlyOthers = finding(finds(sampleFoundServers.items), [])
export const LongestOthers = finding(
  finds(
    [
      {
        port: 65535,
        program: "a-very-long-program-name-that-somebody-gave-to-their-preview-srv",
        folder: `…${"packages/storefront-preview/".repeat(7)}web`,
        onLocalhost: true,
      },
      { port: 80, program: "nginx", onLocalhost: false },
    ],
    true,
  ),
)
export const CouldNotLook = finding(async () => ({ ok: false, why: "unanswered" }))
export const NoneAndCouldNotLook = finding(
  async () => ({ ok: false, why: "unanswered" }),
  [],
)
export const NoneFound = finding(finds([]), [])
export const OthersWithoutOwn = showing(
  undefined,
  {
    list: async () => ({ ok: false, why: "not_offered" }),
    find: finds(sampleFoundServers.items),
  },
  undefined,
  true,
)
export const OthersOutOfDate: State = (() => {
  let looked = 0
  return {
    ...finding(async () =>
      (looked += 1) === 1
        ? { ok: true, value: sampleFoundServers }
        : { ok: false, why: "unanswered" },
    ),
    play: async ({ find }: PlayContext) => {
      await find("[data-found]")
      document.dispatchEvent(new Event("visibilitychange"))
      await find(".services-found .services-stale")
    },
  }
})()
