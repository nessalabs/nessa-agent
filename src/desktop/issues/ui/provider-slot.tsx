import { useCallback, useEffect, useMemo, useReducer, useRef } from "react"
import { appPlugin, useHostContext, type WidgetHost } from "../../widgets"
import { AppView } from "../../widgets/app/ui/app-view"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectProjectSource, type IssuesState } from "../adapters/store/issues-store"
import { useIssues } from "./issues-context"
import type { IssuesGateway, SlotPagePorts } from "../application/ports"
import {
  closedSlot,
  paintedOf,
  stepSlot,
  waitingOn,
  type SlotEvent,
  type SlotMachine,
  type SlotTold,
  type SlotView,
} from "../model/provider-slot"
import {
  slotAppCalls,
  slotAppServer,
  slotServer,
  slotTool,
  type SlotPageRead,
} from "../adapters/app/slot-app"

const stayPut: WidgetHost = {
  open: () => undefined,
  close: () => undefined,
  openWidget: () => undefined,
  onEscape: () => () => undefined,
}

type Machine = SlotMachine<SlotPageRead>

export function ProviderSlotHere({
  project,
  issueId,
  version,
}: {
  project: string
  issueId: string
  version: number
}) {
  const issues = useIssues()
  const source = useWorkspaceSelector((state) =>
    selectProjectSource(state as unknown as { issues: IssuesState }, project),
  )
  const gateway = useMemo(() => issues.gateway(project), [issues, project])
  const { pages } = issues
  const fence =
    source !== undefined && source !== "unreadable" && source.kind === "provider"
      ? source.version
      : undefined
  const told = useMemo(
    () => (fence === undefined ? undefined : { version, fence }),
    [version, fence],
  )
  if (!told || !gateway?.slot || !pages?.sandbox) return null
  const provider =
    source !== undefined && source !== "unreadable" ? source.availableProvider : undefined
  return (
    <ProviderSlot
      key={issueId}
      issueId={issueId}
      provider={provider ?? "Provider"}
      told={told}
      gateway={gateway}
      ports={pages}
    />
  )
}

function shownPage(view: SlotView<SlotPageRead>): string | undefined {
  const painted = paintedOf(view)
  return painted?.state === "shown" ? painted.page.pageId : undefined
}

function useSlotMachine(close: (pageId: string) => void) {
  const machine = useRef<Machine>(closedSlot)
  const [, render] = useReducer((drawn: number) => drawn + 1, 0)
  const step = useCallback(
    (event: SlotEvent<SlotPageRead>) => {
      const before = machine.current
      const next = stepSlot(before, event)
      machine.current = next
      const shown = shownPage(next.view)
      const was = shownPage(before.view)
      if (was !== undefined && was !== shown) close(was)
      const answered = event.kind === "answer" ? event.answer.page?.pageId : undefined
      if (answered !== undefined && answered !== shown) close(answered)
      if (next !== before) render()
    },
    [close],
  )
  return { machine: machine.current, step }
}

export function ProviderSlot({
  issueId,
  provider,
  told,
  gateway,
  ports,
}: {
  issueId: string
  provider: string
  told: SlotTold
  gateway: IssuesGateway
  ports: SlotPagePorts
}) {
  const { slot, slotClose } = gateway
  const close = useCallback(
    (pageId: string) => void slotClose?.(pageId).catch(() => undefined),
    [slotClose],
  )
  const { machine, step } = useSlotMachine(close)
  useEffect(() => {
    step({ kind: "told", told })
    step({ kind: "open", told })
  }, [step, told])
  useEffect(() => () => step({ kind: "close" }), [step])

  const request = waitingOn(machine.view)
  useEffect(() => {
    if (request === undefined || !slot) return
    let live = true
    slot(issueId).then(
      (answer) => {
        if (!live) {
          if (answer.opened) close(answer.opened.pageId)
          return
        }
        step({
          kind: "answer",
          request,
          answer: {
            issueVersion: answer.issueVersion,
            sourceVersion: answer.sourceVersion,
            ...(answer.opened
              ? {
                  page: {
                    issueId,
                    issueVersion: answer.issueVersion,
                    pageId: answer.opened.pageId,
                    page: answer.opened.page,
                  },
                }
              : {}),
          },
        })
      },
      () => {
        if (live) step({ kind: "failed", request })
      },
    )
    return () => {
      live = false
    }
  }, [request, slot, issueId, step, close])

  const painted = paintedOf(machine.view)
  const read = painted?.state === "shown" ? painted.page : undefined
  if (!read) return null
  return <SlotPage read={read} provider={provider} gateway={gateway} ports={ports} />
}

function SlotPage({
  read,
  provider,
  gateway,
  ports,
}: {
  read: SlotPageRead
  provider: string
  gateway: IssuesGateway
  ports: SlotPagePorts
}) {
  const box = useRef<HTMLElement>(null)
  const context = useHostContext(box, false)
  const { slotCall } = gateway
  const plugin = useMemo(
    () =>
      appPlugin({
        server: slotServer(read.issueId),
        name: provider,
        ports: {
          ...ports,
          server: slotAppServer(read, {
            slotCall: slotCall ?? (() => Promise.reject(new Error("No slot calls here"))),
          }),
          calls: slotAppCalls(read),
        },
      }),
    [read, provider, ports, slotCall],
  )
  return (
    <section
      ref={box}
      className="issue-provider-slot"
      aria-label="From the provider"
      data-prefers-border={read.page.prefersBorder || undefined}
    >
      <AppView
        plugin={plugin}
        id={slotTool}
        place="inline"
        host={stayPut}
        context={context}
      />
    </section>
  )
}
