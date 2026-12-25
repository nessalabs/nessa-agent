// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import type { IssueSlotRead } from "@nessa/client/internal"
import type { IssuesGateway, SlotPagePorts } from "../application/ports"
import { ProviderSlot } from "./provider-slot"

const sandbox = {
  url: "http://127.0.0.1:9999/proxy.html",
  origin: "http://127.0.0.1:9999",
}
const ports: SlotPagePorts = {
  sandbox,
  timers: { after: () => () => {} },
  newId: () => crypto.randomUUID(),
  hostInfo: { name: "Nessa", version: "test" },
  page: () => ({ styles: {}, timeZone: "UTC", platform: "web" }),
}

let root: Root
let container: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  container.remove()
})

function waitingGateway() {
  const reads: {
    resolve: (answer: IssueSlotRead) => void
    reject: (e: Error) => void
  }[] = []
  const closed: string[] = []
  const gateway = {
    slot: () =>
      new Promise<IssueSlotRead>(
        (resolve, reject) => void reads.push({ resolve, reject }),
      ),
    slotCall: async () => ({ outcome: "applied" as const }),
    slotClose: async (pageId: string) => void closed.push(pageId),
  } as unknown as IssuesGateway
  return { gateway, reads, closed }
}

function page(
  version: number,
  fence: number,
  id = `page-${version}-${fence}`,
): IssueSlotRead {
  return {
    issueRevision: version,
    sourceRevision: fence,
    opened: {
      pageId: id,
      page: {
        uri: "ui://provider/issue-details",
        html: `<p>v${version}</p>`,
        inputJson: JSON.stringify({ version: `v${version}` }),
      },
    },
  }
}

const frame = () => container.querySelector<HTMLIFrameElement>("iframe[data-app-frame]")

async function draw(gateway: IssuesGateway, told: { version: number; fence: number }) {
  await act(async () =>
    root.render(
      <ProviderSlot
        issueId="issue-1"
        provider="Atlas"
        told={told}
        gateway={gateway}
        ports={ports}
      />,
    ),
  )
}

async function answer(
  reads: ReturnType<typeof waitingGateway>["reads"],
  at: number,
  value: IssueSlotRead,
) {
  await act(async () => reads[at]?.resolve(value))
}

describe("a provider issue's slot", () => {
  it("draws nothing while it reads, and nothing when the provider offers no page", async () => {
    const { gateway, reads } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    expect(reads).toHaveLength(1)
    expect(container.innerHTML).toBe("")
    await answer(reads, 0, { issueRevision: 1, sourceRevision: 1 })
    expect(container.innerHTML).toBe("")
  })

  it("draws nothing when the read fails", async () => {
    const { gateway, reads } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await act(async () => reads[0]?.reject(new Error("down")))
    expect(container.innerHTML).toBe("")
  })

  it("draws the page in the app host, whose document is let reach no network", async () => {
    const { gateway, reads } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await answer(reads, 0, page(1, 1))
    const shown = frame()
    expect(shown?.getAttribute("src")).toBe(sandbox.url)
    const posted: unknown[] = []
    const target = shown?.contentWindow
    if (!target) throw new Error("no frame")
    target.postMessage = ((message: unknown) =>
      void posted.push(message)) as typeof target.postMessage
    await act(async () =>
      window.dispatchEvent(
        new MessageEvent("message", {
          data: {
            jsonrpc: "2.0",
            method: "ui/notifications/sandbox-proxy-ready",
            params: {},
          },
          source: target,
          origin: sandbox.origin,
        }),
      ),
    )
    await act(async () => await new Promise((done) => setTimeout(done, 0)))
    const ready = posted.find(
      (message) =>
        (message as { method?: string }).method ===
        "ui/notifications/sandbox-resource-ready",
    ) as { params: { html: string; policy: string } } | undefined
    expect(ready?.params.html).toContain("<p>v1</p>")
    expect(ready?.params.policy).toContain("connect-src 'none'")
  })

  it("paints only the newest read, keeping the old page while a newer version reads", async () => {
    const { gateway, reads, closed } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await answer(reads, 0, page(1, 1))
    const first = frame()
    await draw(gateway, { version: 2, fence: 1 })
    expect(reads).toHaveLength(2)
    expect(frame()).toBe(first)
    expect(closed).toEqual([])
    await answer(reads, 1, page(2, 1))
    expect(frame()).not.toBeNull()
    expect(frame()).not.toBe(first)
    expect(closed).toEqual(["page-1-1"])
  })

  it("drops a read answered from past a fence it was not told of, ending its page", async () => {
    const { gateway, reads, closed } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await answer(reads, 0, page(1, 2))
    expect(frame()).toBeNull()
    expect(closed).toEqual(["page-1-2"])
  })

  it("ends a page read for a request it no longer waits on", async () => {
    const { gateway, reads, closed } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await draw(gateway, { version: 2, fence: 1 })
    expect(reads).toHaveLength(2)
    await answer(reads, 0, page(1, 1))
    expect(frame()).toBeNull()
    expect(closed).toEqual(["page-1-1"])
    await answer(reads, 1, page(2, 1))
    expect(frame()).not.toBeNull()
  })

  it("ends the page it shows when the issue closes", async () => {
    const { gateway, reads, closed } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await answer(reads, 0, page(1, 1))
    await act(async () => root.render(<></>))
    expect(closed).toEqual(["page-1-1"])
  })

  it("closes the page on a new fence and reads again behind it", async () => {
    const { gateway, reads, closed } = waitingGateway()
    await draw(gateway, { version: 1, fence: 1 })
    await answer(reads, 0, page(1, 1))
    expect(frame()).not.toBeNull()
    await draw(gateway, { version: 1, fence: 2 })
    expect(frame()).toBeNull()
    expect(closed).toEqual(["page-1-1"])
    expect(reads).toHaveLength(2)
    await answer(reads, 1, page(1, 2))
    expect(frame()).not.toBeNull()
  })
})
