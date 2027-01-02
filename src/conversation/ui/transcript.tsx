import {
  offersAuthenticationRecovery,
  signInProvider,
  type SignInAgent,
} from "../../provider-authentication/model/recovery"
import { agentTranscript } from "../adapters/agent-stream/transcript"
import { agentTurnView } from "./agent-transcript-view"
import { WorkActivity, WorkDetails } from "./work-activity"
import {
  MessageScroller,
  MessageScrollerViewport,
  MessageScrollerContent,
  MessageScrollerButton,
} from "@nessa-ui/react/message-scroller"
import { ConversationControls } from "./conversation-controls"
import { ConversationViews } from "./conversation-views"
import { PlanCard } from "./plan-card"
import { planAnswer } from "./plan-words"
import { QuoteSelection } from "./quote-selection"
import type { QuoteRefusal } from "./use-quoted-words"
import * as React from "react"
import {
  ChatBubble,
  ChatMessage,
  ChatMessageActions,
  ChatMessageReceipt,
} from "@nessa-ui/react/chat-bubbles"
import { Button } from "@nessa-ui/react/button"
import { MessageContentView } from "./message-content"
import { PublishedFiles } from "./published-files"
import { TranscriptNotes } from "./transcript-note"
import type { AnsweredAsk } from "../model/answered-ask"
import { turnAnswer } from "../model/message-answer"
import { AnsweredCard } from "./answered-card"
import { ShownBoundary } from "./shown-boundary"
import { SkippedQuestion } from "./skipped-question"
import { UnreadableOverflowLine, UnreadableParts } from "./unreadable-part"
import { AgentMarkdown } from "./agent-markdown"
import { WithScreens } from "./written-screen"
import { ProviderSignInCard } from "../../provider-authentication/ui/provider-sign-in"
import { UsageLimitCard } from "./usage-limit-card"
import { TranscriptDivider } from "@nessa-ui/react/transcript-divider"

import {
  placeNotes,
  placePublished,
  endsInWords,
  type AssistantTurn,
  type Conversation,
  type Note,
  type PublishedFile,
  type QuotedPassage,
  type Receipt,
  type Turn,
  type UserTurn,
} from "../model"
import { canTakeBack, switchingTurn } from "../model/model-pick"
import { waitsForAnswer } from "../application/queries/waits-for-answer"
import { EmptyState } from "./empty-state"
import { Starting, Thinking, WaitingForAnswer } from "./thinking"
import { selectedWork } from "./work-selection"

type TranscriptProps = {
  conversation: Conversation
  ground: "paper" | "ink"
  animateMount: boolean
  streamText: boolean
  emptyState: boolean
  statusLabel: string
  gatewayAvailable: boolean
  onOpenPaste: (text: string) => void
  onOpenQuote: (passage: QuotedPassage) => void
  onReply?: (passage: QuotedPassage) => QuoteRefusal | null
  onProviderSignIn?: (provider: SignInAgent) => Promise<void>
  canSignInToProvider?: (provider: SignInAgent) => Promise<boolean>
  onUsageLimitAutoContinue?: (enabled: boolean) => Promise<void>
  onSendAgain?: (words: string) => void
  onTakeBack?: (turnId: string) => void
  agentName?: string
  ownerAsked?: boolean
}

function sameConversationForTranscript(a: Conversation, b: Conversation): boolean {
  if (a === b) return true
  return (
    a.id === b.id &&
    a.title === b.title &&
    a.turns === b.turns &&
    a.serverConversationId === b.serverConversationId &&
    a.serverReady === b.serverReady &&
    a.phase === b.phase &&
    a.error === b.error &&
    a.failure === b.failure &&
    a.errorTurn === b.errorTurn &&
    a.readError === b.readError &&
    a.revision === b.revision &&
    a.cancellationStatus === b.cancellationStatus &&
    a.controlPending === b.controlPending &&
    a.modelAsked === b.modelAsked &&
    a.remote === b.remote
  )
}

function transcriptPropsEqual(prev: TranscriptProps, next: TranscriptProps): boolean {
  return (
    prev.ground === next.ground &&
    prev.animateMount === next.animateMount &&
    prev.streamText === next.streamText &&
    prev.emptyState === next.emptyState &&
    prev.statusLabel === next.statusLabel &&
    prev.gatewayAvailable === next.gatewayAvailable &&
    prev.onOpenPaste === next.onOpenPaste &&
    prev.onOpenQuote === next.onOpenQuote &&
    prev.onReply === next.onReply &&
    prev.onProviderSignIn === next.onProviderSignIn &&
    prev.canSignInToProvider === next.canSignInToProvider &&
    prev.onUsageLimitAutoContinue === next.onUsageLimitAutoContinue &&
    prev.onSendAgain === next.onSendAgain &&
    prev.onTakeBack === next.onTakeBack &&
    prev.agentName === next.agentName &&
    prev.ownerAsked === next.ownerAsked &&
    sameConversationForTranscript(prev.conversation, next.conversation)
  )
}

export const Transcript = React.memo(function Transcript({
  conversation,
  ground,
  animateMount,
  streamText,
  emptyState,
  statusLabel,
  gatewayAvailable,
  onOpenPaste,
  onOpenQuote,
  onReply,
  onProviderSignIn,
  canSignInToProvider,
  onUsageLimitAutoContinue,
  onSendAgain,
  onTakeBack,
  agentName = "the agent",
  ownerAsked = false,
}: TranscriptProps) {
  const [workFor, setWorkFor] = React.useState<{
    conversationId: string
    key: string
  } | null>(null)
  const waits = waitsForAnswer(conversation)
  const sheetId = React.useId()
  const viewport = React.useRef<HTMLDivElement>(null)
  const normalized = React.useMemo(
    () =>
      agentTranscript(
        conversation.id,
        conversation.turns,
        conversation.remote?.tools ?? [],
      ),
    [conversation.id, conversation.turns, conversation.remote?.tools],
  )
  const rows = React.useMemo(
    () => normalized.turns.map((turn, index) => agentTurnView(turn, normalized, index)),
    [normalized],
  )
  const lastRow = rows.at(-1)
  const lastTurn = conversation.turns.filter((turn) => turn.from === "assistant").at(-1)
  const isWriting = endsInWords(lastTurn?.parts)
  const isBusy =
    conversation.phase === "thinking" ||
    (conversation.phase === "streaming" && !isWriting)
  const isWorking =
    !waits &&
    isBusy &&
    (!lastRow || lastRow.status === "running") &&
    (!conversation.error || conversation.remote?.running === true)
  const segments = rows.flatMap((row) => row.content)
  const missedLast = (rows.at(-1)?.content ?? []).filter(
    (part) => part.skipped !== undefined,
  )
  const openWork = selectedWork(
    segments,
    workFor?.conversationId === conversation.id ? workFor.key : null,
  )
  React.useEffect(() => {
    if (workFor !== null && !openWork) setWorkFor(null)
  }, [openWork, workFor])
  const { users, assistants } = React.useMemo(() => {
    const users = new Map<string, UserTurn>()
    const assistants = new Map<string, AssistantTurn>()
    for (const turn of conversation.turns) {
      if (turn.from === "user") users.set(turn.id, turn)
      else assistants.set(turn.id, turn)
    }
    return { users, assistants }
  }, [conversation.turns])
  const linkedUserIds = new Set(
    rows.flatMap((row) => (row.promptId ? [row.promptId] : [])),
  )
  const waitingUsers = conversation.turns.filter(
    (turn) =>
      turn.from === "user" &&
      (turn.receipt === "queued" || turn.receipt === "waiting") &&
      !linkedUserIds.has(turn.id),
  )
  const switchingFor = switchingTurn(conversation)?.id
  const localInputs = conversation.turns.flatMap((turn) =>
    turn.from === "user" && turn.actionId && turn.receipt !== "delivered"
      ? [{ observedInput: turn.observedInput }]
      : [],
  )
  const provider = signInProvider(conversation.remote?.agent)
  const sentTurns = users.size
  const published = publishedByRow(conversation, rows)
  const cards = cardsByRow(conversation, rows)
  const notes = notesByRow(conversation, rows, waitingUsers)
  const unreadable = unreadableByRow(conversation, rows, waitingUsers)

  return (
    <>
      <MessageScroller key={conversation.id} className="min-h-0 flex-1">
        <MessageScrollerViewport
          ref={viewport}
          className="relative flex flex-col px-3 pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        >
          <MessageScrollerContent
            aria-label={`${conversation.title} transcript, ${sentTurns} sent`}
            className="mt-auto gap-5 select-text"
          >
            {conversation.turns.length === 0 &&
            (conversation.remote?.artifacts ?? []).length === 0 &&
            (conversation.remote?.notes ?? []).length === 0 &&
            (conversation.remote?.unreadable ?? []).length === 0 &&
            !conversation.remote?.unreadableTruncated &&
            conversation.phase === "idle" &&
            emptyState ? (
              <EmptyState
                seed={conversation.id}
                ground={ground}
                animateMount={animateMount}
                statusLabel={statusLabel}
              />
            ) : null}
            <UnreadableParts parts={unreadable.before} />
            <TranscriptNotes notes={notes.before} />
            <PublishedFiles
              conversationId={conversation.serverConversationId}
              files={published.before}
            />
            <TurnCards
              conversation={conversation}
              turns={cards.before}
              gatewayAvailable={gatewayAvailable}
            />
            {rows.map((row) => {
              const user = row.promptId ? users.get(row.promptId) : undefined
              const sourceTurn = row.sourceTurnId
                ? assistants.get(row.sourceTurnId)
                : undefined
              const latest = conversation.turns.at(-1)
              const recovery = sourceTurn?.authenticationRequired ? sourceTurn : undefined
              const usageLimit =
                latest?.from === "assistant" && sourceTurn && sourceTurn.id === latest.id
                  ? sourceTurn.usageLimit
                  : undefined
              const answeredBy = (notice: string | undefined) =>
                notice === undefined
                  ? undefined
                  : sourceTurn?.parts.find(
                      (part) =>
                        part.noticeKind === "question" && part.noticeId === notice,
                    )?.answered
              return (
                <React.Fragment key={row.key}>
                  {user && (
                    <ShownBoundary of={user}>
                      <TurnRow
                        turn={user}
                        onSendAgain={onSendAgain}
                        conversationId={conversation.serverConversationId}
                        streaming={false}
                        animateMount={animateMount}
                        onOpenPaste={onOpenPaste}
                        onOpenQuote={onOpenQuote}
                      />
                    </ShownBoundary>
                  )}
                  <ShownBoundary of={sourceTurn ?? row.key}>
                    {row.content.map((part) => (
                      <React.Fragment key={part.key}>
                        {part.work && (
                          <WorkActivity
                            work={part.work}
                            running={!waits && (part.running ?? false)}
                            seed={conversation.id}
                            expanded={
                              workFor?.conversationId === conversation.id &&
                              workFor.key === part.key
                            }
                            sheetId={sheetId}
                            onOpen={() =>
                              setWorkFor({
                                conversationId: conversation.id,
                                key: part.key,
                              })
                            }
                          />
                        )}
                        {part.text && (
                          <AssistantPartRow
                            text={part.text}
                            streaming={row.status === "running" && streamText}
                            animateMount={animateMount}
                          />
                        )}
                        {part.skipped ? (
                          <SkippedQuestion
                            skipped={part.skipped}
                            turnId={sourceTurn?.turnId}
                            conversation={conversation}
                            missed={
                              part === missedLast.at(-1) && waitingUsers.length === 0
                                ? missedLast.flatMap(({ skipped }) => skipped ?? [])
                                : undefined
                            }
                            ownerAsked={ownerAsked}
                            reachable={gatewayAvailable}
                            agentName={agentName}
                            onAskAgain={onSendAgain}
                          />
                        ) : null}
                        {part.notice !== undefined && !part.skipped && (
                          <Notice
                            text={part.notice}
                            answered={answeredBy(part.questionNotice)}
                          />
                        )}
                      </React.Fragment>
                    ))}
                    <PublishedFiles
                      conversationId={conversation.serverConversationId}
                      files={published.byRow.get(row.key) ?? []}
                    />
                    <TurnCards
                      conversation={conversation}
                      turns={cards.byRow.get(row.key)}
                      gatewayAvailable={gatewayAvailable}
                    />
                    {usageLimit ? (
                      <UsageLimitCard
                        key={`${row.key}:usage-limit`}
                        limit={usageLimit}
                        enabled={conversation.remote?.usageLimitAutoContinue === true}
                        onChange={onUsageLimitAutoContinue}
                      />
                    ) : null}
                    {provider &&
                    offersAuthenticationRecovery(
                      recovery?.turnId,
                      conversation.remote?.latestInputId,
                      localInputs,
                    ) ? (
                      <React.Fragment key={`${row.key}:auth`}>
                        <ProviderSignInCard
                          provider={provider}
                          onSignIn={onProviderSignIn}
                          canSignIn={canSignInToProvider}
                        />
                        {recovery?.requiredWorkFailed === true ? (
                          <TurnStatus status={row.status} />
                        ) : null}
                      </React.Fragment>
                    ) : user?.notSent ||
                      (usageLimit && sourceTurn?.requiredWorkFailed !== true) ? null : (
                      <TurnStatus key={`${row.key}:status`} status={row.status} />
                    )}
                    <UnreadableParts parts={unreadable.byRow.get(row.key) ?? []} />
                    <TranscriptNotes notes={notes.byRow.get(row.key) ?? []} />
                  </ShownBoundary>
                </React.Fragment>
              )
            })}
            <PublishedFiles
              conversationId={conversation.serverConversationId}
              files={published.after}
            />
            {waitingUsers.map((turn) => (
              <React.Fragment key={`${turn.id}:waiting`}>
                <ShownBoundary of={turn}>
                  <TurnRow
                    turn={turn}
                    onTakeBack={onTakeBack}
                    isSwitching={turn.id === switchingFor}
                    conversationId={conversation.serverConversationId}
                    streaming={false}
                    animateMount={animateMount}
                    onOpenPaste={onOpenPaste}
                    onOpenQuote={onOpenQuote}
                  />
                </ShownBoundary>
                <UnreadableParts
                  parts={unreadable.byWaiting.get(turn.turnId ?? "") ?? []}
                />
                <TranscriptNotes notes={notes.byWaiting.get(turn.turnId ?? "") ?? []} />
              </React.Fragment>
            ))}
            {conversation.remote?.unreadableTruncated ? <UnreadableOverflowLine /> : null}
            {waits ? <WaitingForAnswer /> : null}
            {isWorking && !conversation.readError ? (
              <Thinking motion={animateMount} />
            ) : null}
            {conversation.phase === "starting" &&
            !conversation.readError &&
            !conversation.error ? (
              <Starting />
            ) : null}
            <ConversationControls conversation={conversation} />
          </MessageScrollerContent>
          {onReply ? <QuoteSelection surface={viewport} onReply={onReply} /> : null}
        </MessageScrollerViewport>
        <MessageScrollerButton className="nessa-latest-button" />
      </MessageScroller>
      {openWork?.work && (
        <WorkDetails
          work={openWork.work}
          running={!waits && (openWork.running ?? false)}
          sheetId={sheetId}
          onClose={() => setWorkFor(null)}
        />
      )}
    </>
  )
}, transcriptPropsEqual)

const agentWords = (text: string, isWriting: boolean) => (
  <AgentMarkdown streaming={isWriting}>{text}</AgentMarkdown>
)

const AssistantPartRow = React.memo(function AssistantPartRow({
  text,
  streaming,
  animateMount,
}: {
  text: string
  streaming: boolean
  animateMount: boolean
}) {
  return (
    <ChatMessage tone="received" animateIn={animateMount}>
      <ChatBubble>
        <WithScreens text={text} isWriting={streaming} words={agentWords} />
      </ChatBubble>
    </ChatMessage>
  )
})

const TurnRow = React.memo(function TurnRow({
  onOpenPaste,
  onOpenQuote,
  onSendAgain,
  onTakeBack,
  isSwitching = false,
  turn,
  conversationId,
  streaming,
  animateMount,
}: {
  turn: Turn
  conversationId: string | undefined
  onOpenPaste: (text: string) => void
  onOpenQuote: (passage: QuotedPassage) => void
  onSendAgain?: (words: string) => void
  onTakeBack?: (turnId: string) => void
  isSwitching?: boolean
  streaming: boolean
  animateMount: boolean
}) {
  const answer = turn.from === "user" ? turnAnswer(turn) : undefined
  if (answer && turn.from === "user")
    return (
      <div className="flex flex-col" data-message-answer={turn.id}>
        <AnsweredCard ask={answer} />
        {turn.notSent ? (
          <NotSent words={turn.notSent.words} onSendAgain={onSendAgain} />
        ) : turn.receipt === "delivered" ? null : (
          <ChatMessageReceipt className="self-end">
            {receiptLabel(turn.receipt)}
          </ChatMessageReceipt>
        )}
      </div>
    )
  return (
    <ChatMessage
      tone={turn.from === "user" ? "sent" : "received"}
      animateIn={animateMount}
    >
      <ChatBubble>
        {turn.from === "user" ? (
          <>
            {turn.agent ? (
              <p data-message-agent={turn.agent.sessionId}>
                Sent by an agent in chat{" "}
                <bdi title={turn.agent.sessionId}>{turn.agent.sessionId.slice(0, 8)}</bdi>
              </p>
            ) : null}
            {turn.plugin !== undefined ? (
              <p data-message-plugin={turn.plugin}>Sent by {turn.plugin}, a plugin</p>
            ) : null}
            <MessageContentView
              content={turn.content}
              conversationId={conversationId}
              onOpenPaste={onOpenPaste}
              onOpenQuote={onOpenQuote}
            />
          </>
        ) : (
          <WithScreens text={turn.text} isWriting={streaming} words={agentWords} />
        )}
      </ChatBubble>
      {turn.from !== "user" ? null : turn.notSent ? (
        <NotSent words={turn.notSent.words} onSendAgain={onSendAgain} />
      ) : turn.receipt === "waiting" ? (
        <Waiting
          isSwitching={isSwitching}
          onTakeBack={
            onTakeBack && canTakeBack(turn) ? () => onTakeBack(turn.id) : undefined
          }
        />
      ) : (
        <ChatMessageActions>
          <ChatMessageReceipt>{receiptLabel(turn.receipt)}</ChatMessageReceipt>
        </ChatMessageActions>
      )}
    </ChatMessage>
  )
})

function NotSent({
  words,
  onSendAgain,
}: {
  words: string | undefined
  onSendAgain: ((words: string) => void) | undefined
}) {
  return (
    <span
      role="status"
      data-message-not-sent=""
      className="mt-1.5 flex items-center gap-1 self-end"
    >
      <ChatMessageReceipt className="mt-0 text-(--nessa-attention)">
        Not sent
      </ChatMessageReceipt>
      {words === undefined || onSendAgain === undefined ? null : (
        <>
          <span aria-hidden="true" className="nessa-text-2 text-muted-foreground">
            ·
          </span>
          <Button
            variant="plain"
            size="22"
            shape="pill"
            className="text-foreground"
            onClick={() => onSendAgain(words)}
          >
            Send again
          </Button>
        </>
      )}
    </span>
  )
}

function Waiting({
  isSwitching,
  onTakeBack,
}: {
  isSwitching: boolean
  onTakeBack: (() => void) | undefined
}) {
  return (
    <span
      role="status"
      data-message-waiting=""
      className="mt-1.5 flex min-h-5.5 items-center gap-1 self-end"
    >
      <ChatMessageReceipt className="mt-0">
        {isSwitching ? "Switching model" : receiptLabel("waiting")}
      </ChatMessageReceipt>
      {isSwitching || !onTakeBack ? null : (
        <>
          <span aria-hidden="true" className="nessa-text-2 text-muted-foreground">
            ·
          </span>
          <Button
            variant="plain"
            size="22"
            shape="pill"
            className="text-foreground"
            onClick={onTakeBack}
          >
            Take back
          </Button>
        </>
      )}
    </span>
  )
}

function TurnCards({
  conversation,
  turns,
  gatewayAvailable,
}: {
  conversation: Conversation
  turns: readonly AssistantTurn[] | undefined
  gatewayAvailable: boolean
}) {
  return turns?.map((turn) => {
    const answer = planAnswer(turn.plan, turn.views)
    return (
      <React.Fragment key={turn.id}>
        <PlanCard plan={turn.plan} answer={answer} />
        <ConversationViews
          conversation={conversation}
          views={answer ? turn.views?.filter((view) => view !== answer) : turn.views}
          gatewayAvailable={gatewayAvailable}
        />
      </React.Fragment>
    )
  })
}

function Notice({ text, answered }: { text: string; answered: AnsweredAsk | undefined }) {
  if (answered) return <AnsweredCard ask={answered} />
  return (
    <p
      role="status"
      className="rounded-lg border border-border/70 bg-muted/50 px-3 py-2 text-xs [overflow-wrap:anywhere]"
    >
      {text}
    </p>
  )
}

function cardsByRow(
  conversation: Conversation,
  rows: readonly { key: string; promptId?: string; sourceTurnId?: string }[],
): {
  before: readonly AssistantTurn[]
  byRow: ReadonlyMap<string, readonly AssistantTurn[]>
} {
  const executionOf = new Map(conversation.turns.map((turn) => [turn.id, turn.turnId]))
  const rowOf = new Map<string, string>()
  for (const row of rows) {
    const shownBy = row.sourceTurnId ?? row.promptId
    const execution = shownBy && executionOf.get(shownBy)
    if (execution) rowOf.set(execution, row.key)
  }
  const before: AssistantTurn[] = []
  const byRow = new Map<string, AssistantTurn[]>()
  let latest: string | undefined
  for (const turn of conversation.turns) {
    latest = (turn.turnId && rowOf.get(turn.turnId)) ?? latest
    if (turn.from !== "assistant" || !(turn.plan || turn.views?.length)) continue
    if (!latest) before.push(turn)
    else byRow.set(latest, [...(byRow.get(latest) ?? []), turn])
  }
  return { before, byRow }
}

function publishedByRow(
  conversation: Conversation,
  rows: readonly { key: string; promptId?: string; sourceTurnId?: string }[],
): {
  byRow: Map<string, PublishedFile[]>
  before: PublishedFile[]
  after: PublishedFile[]
} {
  const files = conversation.remote?.artifacts ?? []
  const byRow = new Map<string, PublishedFile[]>()
  if (files.length === 0) return { byRow, before: [], after: [] }
  const rowOf = rowsByExecution(conversation, rows, "first")
  const placed = placePublished(files, rowOf.keys())
  for (const [execution, published] of placed.byExecution) {
    const row = rowOf.get(execution)
    if (row !== undefined) byRow.set(row, published)
  }
  return { byRow, before: placed.before, after: placed.after }
}

function notesByRow(
  conversation: Conversation,
  rows: readonly { key: string; promptId?: string; sourceTurnId?: string }[],
  waitingUsers: readonly Turn[],
): { byRow: Map<string, Note[]>; before: Note[]; byWaiting: Map<string, Note[]> } {
  const notes = conversation.remote?.notes ?? []
  const byRow = new Map<string, Note[]>()
  if (notes.length === 0) return { byRow, before: [], byWaiting: new Map() }
  const rowOf = rowsByExecution(conversation, rows, "last")
  const waiting = waitingUsers.flatMap((turn) => (turn.turnId ? [turn.turnId] : []))
  const placed = placeNotes(notes, rowOf.keys(), waiting)
  for (const [execution, left] of placed.byExecution) {
    const row = rowOf.get(execution)
    if (row !== undefined) byRow.set(row, left)
  }
  return { byRow, before: placed.before, byWaiting: placed.byWaiting }
}

function unreadableByRow(
  conversation: Conversation,
  rows: readonly { key: string; promptId?: string; sourceTurnId?: string }[],
  waitingUsers: readonly Turn[],
): {
  byRow: Map<string, { id: string; afterTurnId?: string }[]>
  before: { id: string; afterTurnId?: string }[]
  byWaiting: Map<string, { id: string; afterTurnId?: string }[]>
} {
  const parts = conversation.remote?.unreadable ?? []
  const byRow = new Map<string, { id: string; afterTurnId?: string }[]>()
  if (parts.length === 0) return { byRow, before: [], byWaiting: new Map() }
  const rowOf = rowsByExecution(conversation, rows, "last")
  const waiting = waitingUsers.flatMap((turn) => (turn.turnId ? [turn.turnId] : []))
  const placed = placeNotes(parts, rowOf.keys(), waiting)
  for (const [execution, left] of placed.byExecution) {
    const row = rowOf.get(execution)
    if (row !== undefined) byRow.set(row, left)
  }
  return { byRow, before: placed.before, byWaiting: placed.byWaiting }
}

function rowsByExecution(
  conversation: Conversation,
  rows: readonly { key: string; promptId?: string; sourceTurnId?: string }[],
  which: "first" | "last",
): Map<string, string> {
  const executionOf = new Map(
    conversation.turns.flatMap((turn) =>
      turn.turnId ? [[turn.id, turn.turnId] as const] : [],
    ),
  )
  const rowOf = new Map<string, string>()
  for (const row of rows) {
    const execution =
      (row.promptId && executionOf.get(row.promptId)) ||
      (row.sourceTurnId && executionOf.get(row.sourceTurnId))
    if (execution && (which === "last" || !rowOf.has(execution)))
      rowOf.set(execution, row.key)
  }
  return rowOf
}

function TurnStatus({ status }: { status: string }) {
  if (["running", "completed"].includes(status)) return null
  return (
    <TranscriptDivider role="status" className="[overflow-wrap:anywhere]">
      {status === "cancelled" ? "Cancelled" : status}
    </TranscriptDivider>
  )
}

function receiptLabel(receipt: Receipt) {
  return {
    delivered: "Seen",
    accepted: "Sent",
    queued: "Queued",
    sending: "Sending",
    waiting: "Waiting",
    unknown: "Delivery unknown",
    failed: "Not sent",
  }[receipt]
}
