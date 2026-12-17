import { useEffect, useMemo, useReducer, useRef } from "react"
import { AppView, appPlugin, useHostContext, type WidgetHost } from "../../widgets"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectProjectSource, type IssuesState } from "../adapters/store/issues-store"
import { useIssues } from "./issues-context"
import type { IssuesGateway, SlotPagePorts } from "../application/ports"
import {
  closedSlot,
  paintedOf,
  stepSlot,
  waitingOn,
  type SlotMachine,
  type SlotTold,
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
  const fence = source !== undefined && source !== "unreadable" && source.kind === "provider"
    ? source.version
    : undefined
  const told = useMemo(
    () => (fence === undefined ? undefined : { version, fence }),
    [version, fence],
  )
  if (!told || !gateway?.slot || !pages?.sandbox) return null
  return <ProviderSlot issueId={issueId} told={told} gateway={gateway} ports={pages} />
}

export function ProviderSlot({
  issueId,
  told,
  gateway,
  ports,
}: {
  issueId: string
  told: SlotTold
  gateway: IssuesGateway
  ports: SlotPagePorts
}) {
  const [machine, step] = useReducer(
    stepSlot<SlotPageRead>,
    closedSlot as Machine,
  )
  useEffect(() => {
    step({ kind: "told", told })
    step({ kind: "open", told })
  }, [told])
  useEffect(() => () => step({ kind: "close" }), [])

  const request = waitingOn(machine.view)
  const { slot } = gateway
  useEffect(() => {
    if (request === undefined || !slot) return
    let live = true
    slot(issueId).then(
      (answer) => {
        if (!live) return
        step({
          kind: "answer",
          request,
          answer: {
            issueVersion: answer.issueVersion,
            sourceVersion: answer.sourceVersion,
            ...(answer.page
              ? {
                  page: {
                    issueId,
                    issueVersion: answer.issueVersion,
                    sourceVersion: answer.sourceVersion,
                    page: answer.page,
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
  }, [request, slot, issueId])

  const painted = paintedOf(machine.view)
  const read = painted?.state === "shown" ? painted.page : undefined
  if (!read) return null
  return <SlotPage read={read} gateway={gateway} ports={ports} />
}

function SlotPage({
  read,
  gateway,
  ports,
}: {
  read: SlotPageRead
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
        name: "Provider",
        ports: {
          ...ports,
          server: slotAppServer(read, {
            slotCall: slotCall ?? (() => Promise.reject(new Error("No slot calls here"))),
          }),
          calls: slotAppCalls(read),
        },
      }),
    [read, ports, slotCall],
  )
  return (
    <section
      ref={box}
      className="issue-provider-slot"
      aria-label="From the provider"
      data-prefers-border={read.page.prefersBorder || undefined}
    >
      <AppView plugin={plugin} id={slotTool} place="inline" host={stayPut} context={context} />
    </section>
  )
}
