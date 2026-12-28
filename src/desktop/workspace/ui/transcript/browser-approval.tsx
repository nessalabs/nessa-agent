import { useMemo } from "react"
import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { DesktopIcon } from "../../../ui/icons"
import { approve, deny } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectAnswer, selectSession } from "../../adapters/store/selectors"
import { answeredElsewhere, answering } from "../../application/workspace-state"
import { useDescribedElements } from "../../adapters/host/browser-describe"
import { useRememberedSession } from "../../adapters/store/remembered-session"
import { offers } from "../../model/viewer"
import { useViewer } from "../panes/use-viewer"
import { shownWhole, type Approval, type StepPart } from "../../model/transcript"
import { agentName, agentOf } from "../../model/workspace-index"
import {
  browserHead,
  foldedLine,
  hostOf,
  stepRow,
  type BrowserAsk,
  type BrowserCardTab,
  type BrowserElement,
} from "../../model/browser-ask"
import { ApprovalActions } from "./approval-request"
import { failureCopy } from "../failure-copy"
import { Saying } from "./said"

import "./browser-approval.css"

function SiteLetter({ site }: { site: string }) {
  return (
    <span className="workspace-approval-browser-letter" aria-hidden="true">
      {(site.replace(/^www\./, "").charAt(0) || "·").toUpperCase()}
    </span>
  )
}

function PageRow({ tab }: { tab: BrowserCardTab }) {
  return (
    <div className="workspace-approval-browser-row">
      <SiteLetter site={tab.site} />
      <bdi className="workspace-approval-browser-title">{tab.title || tab.site}</bdi>
      <bdi className="workspace-approval-browser-address">{tab.site}</bdi>
    </div>
  )
}

function TabRows({
  tabs,
  sites,
  omitted = 0,
}: {
  tabs: readonly BrowserCardTab[]
  sites: readonly string[]
  omitted?: number
}) {
  const unmatched = sites.filter((site) => !tabs.some((tab) => tab.site === site))
  return (
    <ul className="workspace-approval-browser-list" aria-label="Tabs it would see">
      {tabs.map((tab, index) => (
        <li key={index} className="workspace-approval-browser-row">
          <SiteLetter site={tab.site} />
          <bdi className="workspace-approval-browser-title">{tab.title || tab.site}</bdi>
          <bdi className="workspace-approval-browser-address">{tab.site}</bdi>
        </li>
      ))}
      {unmatched.map((site) => (
        <li key={site} className="workspace-approval-browser-row">
          <SiteLetter site={site} />
          <bdi className="workspace-approval-browser-title">{site}</bdi>
        </li>
      ))}
      {omitted > 0 ? (
        <li className="workspace-approval-browser-row workspace-approval-browser-more">
          and {omitted} more {omitted === 1 ? "tab" : "tabs"}
        </li>
      ) : null}
    </ul>
  )
}

function StepRows({
  ask,
  elements,
}: {
  ask: BrowserAsk
  elements: ReadonlyMap<number, BrowserElement> | undefined
}) {
  return (
    <ol className="workspace-approval-browser-steps" aria-label="Steps">
      {ask.steps.map((step, index) => {
        const row = stepRow(step, elements, index === 0)
        const shown = step.element === undefined ? undefined : elements?.get(step.element)
        return (
          <li key={index}>
            <span className="workspace-approval-browser-verb">
              <Saying said={row.lead} />
            </span>
            <span>
              {row.value !== undefined ? (
                <>
                  <q className="workspace-approval-browser-value">
                    <bdi>{row.value}</bdi>
                    {row.more ? <i>… +{row.more} more characters</i> : null}
                  </q>{" "}
                </>
              ) : null}
              <Saying said={row.said} />
              {shown?.labelled ? (
                <span className="workspace-approval-browser-warn">
                  {" "}
                  (labelled “<bdi>{shown.labelled}</bdi>”)
                </span>
              ) : null}
              {shown?.hidden ? (
                <span className="workspace-approval-browser-warn">
                  {" "}
                  (hidden on the page)
                </span>
              ) : null}
            </span>
          </li>
        )
      })}
    </ol>
  )
}

export function BrowserApprovalHead({
  review,
  ask,
  agent,
  steps,
}: {
  review: string
  ask: BrowserAsk
  agent: string
  steps?: "listed-below" | "not-listed"
}) {
  const elements = useDescribedElements(review, ask)
  return <Saying said={browserHead(ask, agent, elements, steps)} />
}

export function BrowserApprovalBody({
  review,
  ask,
}: {
  review: string
  ask: BrowserAsk
}) {
  const elements = useDescribedElements(review, ask)
  switch (ask.tool) {
    case "browser_tabs":
      return <TabRows tabs={ask.tabs} sites={ask.sites} omitted={ask.tabsOmitted} />
    case "browser_read":
    case "browser_screenshot": {
      const tab =
        ask.tabs[0] ?? (ask.site ? { title: ask.site, site: ask.site } : undefined)
      return tab ? <PageRow tab={tab} /> : null
    }
    case "browser_navigate":
      return ask.url ? (
        <div className="workspace-approval-browser-row">
          <SiteLetter site={hostOf(ask.url) ?? ask.url} />
          <bdi className="workspace-approval-browser-title">
            {ask.url.replace(/^https?:\/\//, "")}
          </bdi>
          <span className="workspace-approval-browser-address workspace-approval-browser-hint">
            in the current tab
          </span>
        </div>
      ) : null
    case "browser_act":
      return <StepRows ask={ask} elements={elements} />
  }
}

export function BrowserFoldedLines({
  sessionId,
  steps,
}: {
  sessionId: string
  steps: readonly StepPart[]
}) {
  const model = useRememberedSession(sessionId)?.model
  const asked = steps.flatMap((step, index) =>
    step.browser ? [{ key: step.id ?? `step-${index}`, browser: step.browser }] : [],
  )
  if (asked.length === 0) return null
  const agent = model ? agentName(agentOf(model)) : "The agent"
  return (
    <>
      {asked.map(({ key, browser }) => {
        return (
          <p
            key={key}
            className="workspace-approval-folded nessa-text-2"
            data-browser-answered={browser.answered}
          >
            <DesktopIcon name={browser.answered === "denied" ? "close" : "check"} />
            <span>
              <Saying
                said={foldedLine(browser.tool, browser.answered, agent, browser.site)}
              />
            </span>
          </p>
        )
      })}
    </>
  )
}

export function BrowserTabAsks({ tabId }: { tabId: string }) {
  const transcripts = useWorkspaceSelector((state) => state.workspace.transcripts)
  const asks = useMemo(
    () =>
      Object.entries(transcripts).flatMap(([sessionId, transcript]) =>
        (transcript?.approvals ?? []).flatMap((approval) =>
          approval.browser?.tab === tabId
            ? [{ sessionId, approval, ask: approval.browser }]
            : [],
        ),
      ),
    [transcripts, tabId],
  )
  if (asks.length === 0) return null
  return (
    <>
      {asks.map(({ sessionId, approval, ask }) => (
        <BrowserTabAsk
          key={`${sessionId}:${approval.id}`}
          sessionId={sessionId}
          approval={approval}
          ask={ask}
        />
      ))}
    </>
  )
}

function BrowserTabAsk({
  sessionId,
  approval,
  ask,
}: {
  sessionId: string
  approval: Approval
  ask: BrowserAsk
}) {
  const dispatch = useWorkspaceDispatch()
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId))?.model
  const answer = useWorkspaceSelector((state) =>
    selectAnswer(state, sessionId, approval.id),
  )
  const viewer = useViewer(sessionId)
  if (!offers("conversation", viewer).own) return null
  if (answeredElsewhere(answer, approval.id)) return null
  const agent = model ? agentOf(model) : undefined
  return (
    <div
      className="workspace-browser-ask"
      data-asks
      role="group"
      aria-label="Agent asks about this tab"
      data-review={approval.id}
    >
      {agent ? (
        <span className="workspace-approval-mark" aria-hidden="true">
          <AgentMark id={agent} name={agentName(agent)} />
        </span>
      ) : null}
      <div className="workspace-browser-ask-head">
        <BrowserApprovalHead
          review={approval.id}
          ask={ask}
          agent={agent ? agentName(agent) : "The agent"}
        />
        {answer?.failure ? (
          <div
            className="workspace-approval-failure workspace-browser-ask-failure"
            role="status"
          >
            {failureCopy(answer.failure)}
          </div>
        ) : null}
      </div>
      <ApprovalActions
        options={approval.options}
        disabled={answering(answer, approval.id) || !shownWhole(approval)}
        onAnswer={(option) =>
          void dispatch(
            option.choice === "deny"
              ? deny({
                  sessionId,
                  approvalId: approval.id,
                  initiator: "person",
                  optionId: option.id,
                  shownIn: "browser-tab",
                })
              : approve({
                  sessionId,
                  approvalId: approval.id,
                  scope: option.choice,
                  initiator: "person",
                  optionId: option.id,
                  shownIn: "browser-tab",
                }),
          )
        }
      />
    </div>
  )
}
