import { useMemo, useRef, useState, type KeyboardEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { Kbd } from "@nessa-ui/react/kbd"
import { SearchField } from "@nessa-ui/react/search-field"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import type { IssueCard } from "@nessa/client"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels, selectView } from "../../workspace/adapters/store/selectors"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { IssueStatusId } from "../model/board"
import { everyCards, everyPhase } from "../model/every-project"
import { shownStatus } from "../model/issue-copy"
import { issueTabs, listRows, tabCounts, type IssueTab } from "../model/issue-list"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { StatusRing } from "./issue-glyphs"
import { IssueDetail } from "./issue-detail"
import { IssuesList } from "./issues-list"
import { useEveryCopies, useProjectOf } from "./every-project"
import { useFollowProject } from "./issues-context"
import { NewIssue } from "./issues-view"

const phaseWords: Partial<Record<string, string>> = {
  loading: "Loading…",
  down: "Reconnecting…",
  replacing: "Catching up…",
}

function typedOutsideAField(event: KeyboardEvent): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey) return false
  const target = event.target as HTMLElement
  return !target.closest("input, textarea, select, [contenteditable='true']")
}

export function AllIssuesView({
  onOpenPage,
  onOpenThread,
}: {
  onOpenPage: (project: string, issueId: string) => void
  onOpenThread: (threadId: string) => void
}) {
  const copies = useEveryCopies()
  const projectOf = useProjectOf()
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  const channels = useWorkspaceSelector(selectChannels)
  const chosen = useWorkspaceSelector(selectView).channelId
  const [tab, setTab] = useState<IssueTab>("active")
  const [query, setQuery] = useState("")
  const [peek, setPeek] = useState<string | null>(null)
  const [creating, setCreating] = useState(false)
  const search = useRef<HTMLInputElement>(null)
  const listed = useMemo(() => everyCards(copies, projectOf), [copies, projectOf])
  const byId = useMemo(
    () => new Map(listed.map((each) => [each.card.issueId, each])),
    [listed],
  )
  const copyOf = useMemo(
    () => new Map(copies.map(({ gatewayId, copy }) => [gatewayId, copy])),
    [copies],
  )
  const status = useMemo(
    () => (card: IssueCard) => {
      const copy = copyOf.get(byId.get(card.issueId)?.gatewayId ?? "")
      return (copy ? shownStatus(copy, card) : card.status) as IssueStatusId
    },
    [byId, copyOf],
  )
  const waiting = useMemo(
    () => (card: IssueCard) => {
      const threadId = card.lead?.threadId
      const at = byId.get(card.issueId)
      if (!threadId || !at) return false
      const id = qualifyEntityId(at.gatewayId, threadId)
      return Object.hasOwn(sessions, id) && sessions[id]?.status === "needs-you"
    },
    [byId, sessions],
  )
  const cards = useMemo(() => listed.map((each) => each.card), [listed])
  const rows = useMemo(
    () => listRows(cards, { tab, query, status, waiting }),
    [cards, tab, query, status, waiting],
  )
  const counts = useMemo(() => tabCounts(cards.map(status)), [cards, status])
  const phase = everyPhase(copies)
  const target =
    chosen && channels.some((channel) => channel.id === chosen)
      ? chosen
      : (channels[0]?.id ?? null)
  const projectFor = (card: IssueCard) => byId.get(card.issueId)?.project ?? ""
  const open = (issueId: string) => {
    const at = byId.get(issueId)
    if (at) onOpenPage(at.project, issueId)
  }
  const peeked = peek ? byId.get(peek) : undefined
  useFollowProject(peeked?.project ?? null)

  return (
    <div
      className="issues-view"
      data-scope="all"
      data-showing="list"
      data-phase={phase}
      onKeyDown={(event) => {
        if (!typedOutsideAField(event)) return
        if (event.key === "c" && target) setCreating(true)
        else if (event.key === "/") search.current?.focus()
        else return
        event.preventDefault()
      }}
    >
      <header className="issues-bar issues-header">
        <h1 className="issues-title">Issues</h1>
        <span className="issues-spacer" />
        {target ? (
          <Button
            variant="inverse"
            size="30"
            press="scale"
            className="issues-new-button"
            onClick={() => setCreating(true)}
          >
            <DesktopIcon name="add" />
            New issue
          </Button>
        ) : null}
      </header>
      <div className="issues-tabs-row">
        <Tabs value={tab} onValueChange={(value) => setTab(value as IssueTab)}>
          <TabsList aria-label="Which issues" className="issues-tabs">
            {issueTabs.map((each) => (
              <TabsTrigger key={each.id} value={each.id} className="issues-tab">
                {each.label}
                <span className="issues-count">{counts[each.id]}</span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <span className="issues-spacer" />
        <SearchField
          ref={search}
          className="issues-search"
          aria-label="Search issues"
          placeholder="Search"
          value={query}
          onValueChange={setQuery}
          shortcut="/"
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setQuery("")
              event.currentTarget.blur()
            }
          }}
        />
      </div>
      <div className="issues-status" aria-live="polite">
        {phaseWords[phase] ? (
          <span className="issues-phase">{phaseWords[phase]}</span>
        ) : null}
      </div>
      <div className="issues-body">
        {cards.length === 0 && phase === "ended" ? (
          <EmptyState
            title="No issues here"
            description="No gateway this window is connected to keeps issues."
          />
        ) : cards.length === 0 && phase !== "live" ? null : cards.length === 0 ? (
          <EmptyState
            title="No issues yet"
            description="Say what should be true when it is done, and hand it to a thread."
          />
        ) : rows.length === 0 ? (
          <EmptyState
            title={query.trim() ? "Nothing matches" : "Nothing here"}
            description={
              query.trim() ? "Try fewer words." : "Issues in this tab show up here."
            }
          />
        ) : (
          <IssuesList
            projectOf={projectFor}
            rows={rows}
            pending={(issueId) => {
              const copy = copyOf.get(byId.get(issueId)?.gatewayId ?? "")
              return copy ? Object.hasOwn(copy.pending, issueId) : false
            }}
            onOpen={open}
            onPeek={setPeek}
          />
        )}
      </div>
      <footer className="issues-keys" aria-hidden="true">
        <Kbd>J</Kbd>
        <Kbd>K</Kbd>
        <span>move</span>
        <Kbd>↵</Kbd>
        <span>open</span>
        <Kbd>Space</Kbd>
        <span>peek</span>
        {target ? (
          <>
            <Kbd>C</Kbd>
            <span>new</span>
          </>
        ) : null}
      </footer>
      {peek && peeked ? (
        <Dialog
          open
          size="full"
          title="Issue"
          className="issues-peek"
          overlayClassName="issues-peek-overlay"
          showCloseButton={false}
          onOpenChange={(next) => {
            if (!next) setPeek(null)
          }}
        >
          <div className="issues-peek-bar">
            <StatusRing status={status(peeked.card)} />
            <span className="issues-peek-number">#{peeked.card.number}</span>
            <span className="issues-spacer" />
            <Button
              variant="plain"
              size="28"
              onClick={() => {
                setPeek(null)
                onOpenPage(peeked.project, peeked.card.issueId)
              }}
            >
              Open page
            </Button>
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Close"
              onClick={() => setPeek(null)}
            >
              <DesktopIcon name="close" />
            </Button>
          </div>
          <div className="issues-peek-body">
            <IssueDetail
              key={peek}
              project={peeked.project}
              issueId={peek}
              variant="peek"
              onOpenThread={onOpenThread}
              onOpenIssue={setPeek}
            />
          </div>
        </Dialog>
      ) : null}
      {creating && target ? (
        <NewIssue project={target} onClose={() => setCreating(false)} />
      ) : null}
    </div>
  )
}
