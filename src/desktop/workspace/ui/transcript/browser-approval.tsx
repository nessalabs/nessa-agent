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
import { Saying } from "./said"

import "./browser-approval.css"

/** A site's letter, drawn here: asking the site for its icon would reach it before anything is allowed. */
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

/** The tabs the gateway listed for the card, then any site it named with no tab row. */
function TabRows({
  tabs,
  sites,
}: {
  tabs: readonly BrowserCardTab[]
  sites: readonly string[]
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
        const row = stepRow(step, elements)
        const shown = step.element === undefined ? undefined : elements?.get(step.element)
        return (
          <li key={index}>
            <span className="workspace-approval-browser-verb">{row.verb}</span>
            <span>
              {row.value !== undefined ? (
                <>
                  <q className="workspace-approval-program workspace-approval-browser-value">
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

/** The head of a browser card, worded from what the gateway checks. */
export function BrowserApprovalHead({
  review,
  ask,
  agent,
}: {
  review: string
  ask: BrowserAsk
  agent: string
}) {
  const elements = useDescribedElements(review, ask)
  return <Saying said={browserHead(ask, agent, elements)} />
}

/** What a browser card shows of what it asks: the page, the tabs, the address, or the steps. */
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
      return <TabRows tabs={ask.tabs} sites={ask.sites} />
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
          <span className="workspace-approval-browser-address">in the current tab</span>
        </div>
      ) : null
    case "browser_act":
      return <StepRows ask={ask} elements={elements} />
  }
}

/**
 * One line for each browser step that asked first, under its steps and shown
 * whether they are open or not: what the person answered, read only from the
 * step's result, so a card answered anywhere folds to the same words.
 */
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

/**
 * Every open browser ask about `tabId`, across the chats this window has
 * loaded, as one slim bar each above that tab's page. A bar answers the same
 * review its chat card does, with the same answers, so answering either one
 * answers both; nothing here takes focus or waits before it can be pressed.
 */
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
  // Only the chat's owner answers its reviews, as on its card; a shared
  // chat's tab ids name someone else's tabs.
  if (!offers("conversation", viewer).own) return null
  if (answeredElsewhere(answer, approval.id)) return null
  const agent = model ? agentOf(model) : undefined
  return (
    <div
      className="workspace-browser-ask"
      role="group"
      aria-label="Agent asks about this tab"
      data-review={approval.id}
    >
      {agent ? (
        <span className="workspace-browser-ask-mark">
          <AgentMark id={agent} name={agentName(agent)} />
        </span>
      ) : null}
      <p>
        <BrowserApprovalHead
          review={approval.id}
          ask={ask}
          agent={agent ? agentName(agent) : "The agent"}
        />
      </p>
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
                })
              : approve({
                  sessionId,
                  approvalId: approval.id,
                  scope: option.choice,
                  initiator: "person",
                  optionId: option.id,
                }),
          )
        }
      />
    </div>
  )
}
