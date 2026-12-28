import { useMemo, useRef, useState } from "react"
import { useDispatch } from "react-redux"
import { Button } from "@nessa-ui/react/button"
import { EmptyArt } from "@nessa-ui/react/empty-art"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { SearchField } from "@nessa-ui/react/search-field"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import type { IssueCard } from "@nessa/client/internal"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels, selectView } from "../../workspace/adapters/store/selectors"
import { isDefaultChannel } from "../../workspace/model/gateway-id"
import type { IssueStatusId } from "../model/board"
import { everyCards, everyPhase } from "../model/every-project"
import { shownStatus } from "../model/issue-copy"
import { issueTabs, listRows, tabCounts, type IssueTab } from "../model/issue-list"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { issuesActions } from "../adapters/store/issues-store"
import { leadWaits } from "./issue-card"
import { useThreadOf } from "./threads"
import { IssuesList } from "./issues-list"
import { useEveryCopies, useProjectOf } from "./every-project"
import { shows, showsProject } from "../model/computers"
import { useComputers } from "./computers"
import { useFollowProject } from "./issues-context"
import { IssuePeek, NoRows, phaseWords, typedOutsideAField } from "./issues-parts"
import { NewIssue, useCanCreate, useNewTask } from "./issues-view"

export function AllIssuesView({
  onOpenPage,
  onOpenThread,
}: {
  onOpenPage: (project: string, issueId: string, inTab?: boolean) => void
  onOpenThread: (threadId: string) => void
}) {
  const every = useEveryCopies()
  const { computers, filter } = useComputers()
  const copies = useMemo(
    () => every.filter(({ gatewayId }) => shows(filter, gatewayId)),
    [every, filter],
  )
  const projectOf = useProjectOf()
  const threadOf = useThreadOf()
  const allChannels = useWorkspaceSelector(selectChannels)
  const channels = useMemo(
    () => allChannels.filter((channel) => showsProject(filter, channel)),
    [allChannels, filter],
  )
  const chosen = useWorkspaceSelector(selectView).channelId
  const [tab, setTab] = useState<IssueTab>("active")
  const [query, setQuery] = useState("")
  const [peek, setPeek] = useState<string | null>(null)
  const dispatch = useDispatch()
  const setCreating = (open: boolean) =>
    dispatch(open ? issuesActions.newTaskAsked() : issuesActions.newTaskClosed())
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
      const at = byId.get(card.issueId)
      return at ? leadWaits(threadOf, at.gatewayId, card) : false
    },
    [byId, threadOf],
  )
  const cards = useMemo(() => listed.map((each) => each.card), [listed])
  const rows = useMemo(
    () => listRows(cards, { tab, query, status, waiting }),
    [cards, tab, query, status, waiting],
  )
  const counts = useMemo(() => tabCounts(cards.map(status)), [cards, status])
  const phase = everyPhase(copies)
  const chosenTarget =
    chosen && channels.some((channel) => channel.id === chosen)
      ? chosen
      : ((channels.find((channel) => isDefaultChannel(channel.id)) ?? channels[0])?.id ??
        null)
  useFollowProject(chosenTarget)
  const target = useCanCreate(chosenTarget) ? chosenTarget : null
  const asking = useNewTask(chosenTarget)
  const projectFor = (card: IssueCard) => byId.get(card.issueId)?.project ?? ""
  const open = (issueId: string, inTab?: boolean) => {
    const at = byId.get(issueId)
    if (at) onOpenPage(at.project, issueId, inTab)
  }
  const peeked = peek ? byId.get(peek) : undefined
  const filterLabel =
    filter === "all"
      ? undefined
      : computers.find((each) => each.gatewayId === filter.gatewayId)?.label
  useFollowProject(peeked?.project ?? null)

  return (
    <section
      className="issues-view"
      aria-label={filterLabel ? `Tasks on ${filterLabel}` : "Tasks"}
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
      <div className="issues-tabs-row">
        <Tabs value={tab} onValueChange={(value) => setTab(value as IssueTab)}>
          <TabsList aria-label="Which tasks" className="issues-tabs">
            {issueTabs.map((each) => (
              <TabsTrigger key={each.id} value={each.id} className="issues-tab">
                {each.label}
                <span className="issues-count nessa-count">{counts[each.id]}</span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <span className="issues-spacer" />
        <SearchField
          ref={search}
          className="issues-search"
          aria-label="Search tasks"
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
        {target ? (
          <Button
            variant="inverse"
            size="30"
            press="scale"
            className="issues-new-button"
            onClick={() => setCreating(true)}
          >
            <DesktopIcon name="add" />
            New task
          </Button>
        ) : null}
      </div>
      <div className="issues-status" aria-live="polite">
        {phaseWords[phase] ? (
          <span className="issues-phase">{phaseWords[phase]}</span>
        ) : null}
      </div>
      <div className="issues-body">
        {cards.length === 0 && phase === "ended" ? (
          <EmptyState
            title="No tasks here"
            description="No gateway this window is connected to keeps tasks."
          />
        ) : cards.length === 0 && phase !== "live" ? null : cards.length === 0 ? (
          <EmptyState media={<EmptyArt scene="tasks" />} title="No tasks yet" />
        ) : rows.length === 0 ? (
          <NoRows query={query} />
        ) : (
          <IssuesList
            projectOf={projectFor}
            computerOf={
              filter === "all" && computers.length > 1
                ? (card) => byId.get(card.issueId)?.gatewayId
                : undefined
            }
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
      {peek && peeked ? (
        <IssuePeek
          project={peeked.project}
          issueId={peek}
          shown={{ status: status(peeked.card), number: peeked.card.number }}
          onClose={() => setPeek(null)}
          onOpenPage={() => onOpenPage(peeked.project, peeked.card.issueId)}
          onOpenThread={onOpenThread}
          onOpenIssue={(issueId, inTab) =>
            inTab ? open(issueId, true) : setPeek(issueId)
          }
        />
      ) : null}
      {asking && target ? (
        <NewIssue project={target} onClose={() => setCreating(false)} />
      ) : null}
    </section>
  )
}
