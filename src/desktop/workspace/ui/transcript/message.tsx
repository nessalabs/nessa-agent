import { quotedMessageOf } from "../../model/quoted-selections"
import { SentQuoteChips } from "../../../ui/composer-quotes"
import { Fragment, memo, useId, type ReactNode } from "react"
import { PlanInChat } from "./plan-in-chat"
import { ArtifactChips, isArtifact } from "../artifacts/artifact-chip"
import { TranscriptDivider } from "@nessa-ui/react/transcript-divider"
import { KeptState, useKeptState } from "@nessa-ui/react/lib/kept-state"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import { DesktopIcon } from "../../../ui/icons"
import { openSettings, useUsageAccess } from "../../../settings"
import { costLimitWords } from "../../../usage/ui/cost-limit-line"
import {
  PublishedFiles,
  MessageImages,
  TranscriptNote,
  UnreadableOverflowLine,
  UnreadablePartLine,
  type MessageContent,
  type OpenedImage,
  nudgeList,
} from "../../../../conversation"
import { openView, sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectWidgetOpenElsewhere } from "../../adapters/store/selectors"
import { useInlineWidgetHost } from "../../adapters/store/widget-hosts"
import { InlineWidget, type WidgetRef } from "../../../widgets"
import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { agentName } from "../../model/workspace-index"
import { viewSelection, chatGateway } from "../../application/workspace-state"
import { sameSelection, type ModelSelection } from "../../model/model-choice"
import { handoffLine, modelLabel } from "../../model/handoff"
import { type Handoff, refusedOpening } from "../../model/transcript"
import { useSessionModels } from "../../adapters/store/remembered-session"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { paneItemKey, widgetItem } from "../../model/pane-item"
import {
  visibleGroups,
  runSettled,
  terminalLabel,
  type FilePart,
  type Message as MessageValue,
  type MessageApp,
  type TurnMessage,
  type TurnTerminal,
} from "../../model/transcript"
import { reportVerb, threadReportOf } from "../../model/thread-report"
import { appName } from "../../../installed-apps/model/app-name"
import { openingOf } from "../../model/long-message"
import { retryCaptionText, saidUnderMessage, type RetryCaption } from "../../model/retry"
import { turnOf } from "../../model/message-turn"
import { ChatPill, WrittenIn } from "./chat-pill"
import { MessageLink } from "./message-link"
import {
  CaptionDisclosure,
  MessageCaption,
  useRetryEntry,
  type CaptionEntry,
} from "./message-caption"
import { withoutTheTellingLine } from "../../../secrets"
import { AgentProse, RichText } from "./rich-text"
import { named, Saying, type Said } from "./said"
import { SetupTrace } from "./setup-trace"
import { ThreadAskRow } from "./thread-ask-row"
import { ToolSteps } from "./tool-steps"
import { BrowserFoldedLines } from "./browser-approval"
import { UnsentRow } from "./unsent-row"
import type { DraftImage } from "../../model/draft-images"
import type { TranscriptView } from "../../model/transcript-view"

/**
 * Who wrote a message of the person's on their behalf: the app's tool, from
 * its server, each name isolated from the words around it (`said.tsx`).
 */
export function messageAuthor(app: MessageApp): Said {
  return ["Sent by ", named(app.tool), ", from ", named(app.server)]
}

function SwitchMark({ agent }: { agent: string }) {
  return (
    <span className="mr-1.5 inline-flex align-middle [&_svg]:size-3.5">
      <AgentMark id={agent} name={agentName(agent)} />
    </span>
  )
}

function SwitchingRow({
  sessionId,
  target,
}: {
  sessionId: string
  target: ModelSelection
}) {
  const models = useSessionModels(sessionId)
  const current = useWorkspaceSelector(({ workspace }) => {
    const selection = viewSelection(workspace, sessionId)
    return selection && sameSelection(selection, target)
  })
  if (current) return null
  return (
    <TranscriptDivider className="mb-6" data-switching-model="">
      <SwitchMark agent={target.agent} />
      Switching to {modelLabel({ agent: target.agent, model: target.modelId }, models)}
    </TranscriptDivider>
  )
}

function HandoffRow({
  sessionId,
  handoff,
  isNew,
}: {
  sessionId: string
  handoff: Handoff
  isNew: boolean
}) {
  const line = handoffLine(handoff, useSessionModels(sessionId))
  return (
    <div
      className="workspace-message"
      data-role="handoff"
      data-handoff={handoff.kind}
      data-new={isNew || undefined}
    >
      <TranscriptDivider className="[overflow-wrap:anywhere]" meta={line.meta}>
        {handoff.kind === "switch" && handoff.to.agent ? (
          <SwitchMark agent={handoff.to.agent} />
        ) : null}
        {line.label}
      </TranscriptDivider>
    </div>
  )
}

const ownWords = (words: ReactNode) => (
  <div className="workspace-bubble">
    <p>{words}</p>
  </div>
)

/**
 * One message. The person's is a bubble, saying so when it has not reached
 * the agent, and saying above it which MCP App wrote it when one did
 * (`messageAuthor`, #390); the agent's is prose, steps, code, lists,
 * widgets, each a card its plugin draws (`InlineWidget`), and the files it
 * published, each a card the conversation vertical draws and reads back
 * (`PublishedFiles`). A note somebody left is a row of its own, neither
 * (`TranscriptNote`). A record this read could not apply is one line
 * (`UnreadablePartLine`), and so is the point where the agent ran on in a
 * new session, a switch or a fork (`handoffLine`). In the compact view
 * (`transcript-view.ts`) the agent's tool runs are left out, and a reply that
 * was only tool runs draws nothing. Memoised on the message itself, so a
 * reply streaming in renders only the message it grows.
 */
function MessageRow({
  sessionId,
  message,
  isNew,
  view = "detailed",
  refusalCard = false,
  linkable = false,
}: {
  sessionId: string
  message: MessageValue
  /** Arrived while the conversation was open, so it rises into place. */
  isNew: boolean
  /** How much of the agent's work to show; detailed where not said. */
  view?: TranscriptView
  refusalCard?: boolean
  linkable?: boolean
}) {
  const place = linkable ? turnOf(message) : undefined
  const link = place ? <MessageLink sessionId={sessionId} place={place} /> : null
  if (message.role === "note")
    return (
      <div className="workspace-message" data-role="note" data-new={isNew || undefined}>
        <TranscriptNote note={message.note} bubble={ownWords} />
      </div>
    )
  if (message.role === "unreadable")
    return (
      <div
        className="workspace-message"
        data-role="unreadable"
        data-new={isNew || undefined}
      >
        <UnreadablePartLine part={message.unreadable} />
      </div>
    )
  if (message.role === "unreadable-overflow")
    return (
      <div
        className="workspace-message"
        data-role="unreadable-overflow"
        data-new={isNew || undefined}
      >
        <UnreadableOverflowLine />
      </div>
    )
  if (message.role === "handoff")
    return <HandoffRow sessionId={sessionId} handoff={message.handoff} isNew={isNew} />
  if (message.role === "user" && message.nudge)
    return (
      <div className="workspace-message" data-role="nudge" data-new={isNew || undefined}>
        <p className="workspace-thread-report workspace-nudge">
          Asked to show {nudgeList(message.nudge)}
        </p>
        {message.retry && saidUnderMessage(message.retry) ? (
          <FailedRow sessionId={sessionId} failed={message.retry} />
        ) : null}
        {message.terminal && !message.terminal.onMessage ? (
          <TurnTerminalMark sessionId={sessionId} terminal={message.terminal} />
        ) : null}
      </div>
    )
  if (message.role === "user") {
    // A thread's report reaches the agent whole; here it is one line: the
    // thread, and what it did (`model/thread-report.ts`).
    const first = message.parts[0]
    const report = first?.kind === "text" ? threadReportOf(first.text) : null
    if (
      report &&
      message.agent?.sessionId === report.thread &&
      message.agent.turnId === report.execution
    )
      return (
        <div
          className="workspace-message"
          data-role="thread-report"
          data-message-agent={message.agent.sessionId}
          data-new={isNew || undefined}
        >
          <p className="workspace-thread-report" data-outcome={report.outcome}>
            <span>Agent report from </span>
            <span className="workspace-thread-report-who">
              <ChatPill sessionId={report.thread} />
              <span> {reportVerb(report.outcome)}</span>
            </span>
          </p>
          {message.retry && saidUnderMessage(message.retry) ? (
            <FailedRow sessionId={sessionId} failed={message.retry} />
          ) : null}
          {message.terminal && !message.terminal.onMessage ? (
            <TurnTerminalMark sessionId={sessionId} terminal={message.terminal} />
          ) : null}
        </div>
      )
    const threadAsk = message.artifact?.commentId
      ? { ...message.artifact, commentId: message.artifact.commentId }
      : undefined
    return (
      <div
        className="workspace-message"
        data-role="user"
        data-thread-ask={threadAsk?.commentId}
        data-new={isNew || undefined}
        data-sending={message.delivery?.state === "sending" || undefined}
        data-unsent={message.delivery?.state === "failed" || undefined}
      >
        {message.delivery?.state === "sending" && message.attempt && message.selection ? (
          <SwitchingRow sessionId={sessionId} target={message.selection} />
        ) : null}
        {threadAsk ? (
          <>
            <UserCaption message={message} />
            <ThreadAskRow
              sessionId={sessionId}
              ask={threadAsk}
              text={message.parts
                .flatMap((part) => (part.kind === "text" ? [part.text] : []))
                .join(" ")}
            />
          </>
        ) : (
          <SentWords sessionId={sessionId} message={message} link={link} />
        )}
        {(message.delivery?.state === "failed" ||
          message.delivery?.state === "waiting") &&
        !(refusalCard && refusedOpening(message.delivery)) ? (
          <UnsentRow sessionId={sessionId} message={message} />
        ) : null}
        {message.retry && saidUnderMessage(message.retry) ? (
          <FailedRow sessionId={sessionId} failed={message.retry} />
        ) : null}
        {message.terminal && !message.terminal.onMessage ? (
          <TurnTerminalMark sessionId={sessionId} terminal={message.terminal} />
        ) : null}
      </div>
    )
  }
  const groups = visibleGroups(message.parts, view)
  const widgetOccurrences = new Map<string, number>()
  // A reply that has only just begun streaming has nothing to show yet, nor
  // has one of only tool runs in the compact view. A turn that ended still
  // shows how it ended, even when it said nothing.
  if (
    groups.every(
      (group) => !Array.isArray(group) && group.kind === "text" && !group.text,
    ) &&
    (!message.terminal || message.terminal.onMessage) &&
    (message.plan === undefined || message.working === true)
  )
    return null
  return (
    <div className="workspace-message" data-role="agent" data-new={isNew || undefined}>
      <div className="workspace-message-body">
        {/* How long its machine took, drawn as a tool run is: so the compact
            view, which draws none, leaves it out too. */}
        {message.setup && view === "detailed" ? (
          <SetupTrace sessionId={sessionId} setup={message.setup} />
        ) : null}
        {groups.map((group, index) => {
          if (Array.isArray(group))
            return (
              <KeptState key={index} name={`tools-${index}`}>
                <ToolSteps
                  steps={group}
                  settled={runSettled(
                    group,
                    index === groups.length - 1,
                    message.working === true,
                  )}
                />
                {group.some((step) => step.browser) ? (
                  <BrowserFoldedLines sessionId={sessionId} steps={group} />
                ) : null}
              </KeptState>
            )
          // What the agent said is Markdown, whitespace and all: its line
          // breaks and blank lines are structure, so it is parsed, not set in
          // one paragraph (`AgentProse`).
          if (group.kind === "text")
            return group.text.trim() ? (
              <AgentProse
                key={index}
                text={group.text}
                streaming={message.working}
                fresh={isNew}
                runs={{ conversationId: sessionId, messageId: message.id, part: index }}
              />
            ) : null
          if (group.kind === "code")
            return (
              <pre key={index} className="workspace-code">
                <code>{group.code}</code>
              </pre>
            )
          if (group.kind === "widget") {
            const identity = paneItemKey(widgetItem(group.widget))
            const occurrence = widgetOccurrences.get(identity) ?? 0
            widgetOccurrences.set(identity, occurrence + 1)
            return (
              // Each occurrence keeps its view when surrounding message parts change.
              <MessageWidget
                key={JSON.stringify([identity, occurrence])}
                sessionId={sessionId}
                widget={group.widget}
              />
            )
          }
          if (group.kind === "files") {
            const shown = sessionId ? group.files.filter(isArtifact) : []
            const rest = group.files.filter((file) => !shown.includes(file))
            return (
              <Fragment key={index}>
                {sessionId && shown.length > 0 ? (
                  <ArtifactChips sessionId={sessionId} files={shown} />
                ) : null}
                {rest.length > 0 ? (
                  <Published sessionId={sessionId} files={rest} />
                ) : null}
              </Fragment>
            )
          }
          if (group.kind === "list")
            return (
              <ul key={index} className="workspace-list-items">
                {group.items.map((item, row) => (
                  <li key={row}>
                    <RichText text={item} />
                  </li>
                ))}
              </ul>
            )
          return null
        })}
        {message.plan !== undefined && message.working !== true ? (
          <PlanInChat sessionId={sessionId} executionId={message.plan} />
        ) : null}
      </div>
      {message.terminal && !message.terminal.onMessage ? (
        <TurnTerminalMark sessionId={sessionId} terminal={message.terminal} />
      ) : null}
      {message.working ? null : link}
    </div>
  )
}

export const Message = memo(function Message(
  props: React.ComponentProps<typeof MessageRow>,
) {
  return (
    <WrittenIn value={props.sessionId}>
      <MessageRow {...props} />
    </WrittenIn>
  )
})

/**
 * How a turn ended, in the gateway's words: the status, and its diagnostic
 * when it sent one. Separate from a message this window could not deliver.
 */
/**
 * The line above the person's message (`MessageCaption`): which agent or app
 * sent it, when not the person, and where the gateway's retries of it stand.
 */
function UserCaption({ message, fold }: { message: TurnMessage; fold?: CaptionEntry }) {
  const retry = useRetryEntry(saidUnderMessage(message.retry) ? undefined : message.retry)
  const entries: CaptionEntry[] = []
  if (message.agent)
    entries.push({
      key: "agent",
      data: { "data-message-agent": message.agent.sessionId },
      node: (
        <>
          Sent by an agent in <ChatPill sessionId={message.agent.sessionId} />
        </>
      ),
    })
  else if (message.plugin !== undefined)
    entries.push({
      key: "plugin",
      data: { "data-message-plugin": message.plugin },
      node: <span>Sent by {appName(message.plugin)}, a plugin</span>,
    })
  else if (message.app)
    entries.push({
      key: "app",
      data: { "data-message-app": `${message.app.server}/${message.app.tool}` },
      node: (
        <span>
          <Saying said={messageAuthor(message.app)} />
        </span>
      ),
    })
  if (fold) entries.push(fold)
  if (retry.entry) entries.push(retry.entry)
  return <MessageCaption entries={entries} details={retry.details} />
}

function TurnTerminalMark({
  sessionId,
  terminal,
}: {
  sessionId: string
  terminal: TurnTerminal
}) {
  const usage = useUsageAccess()
  const isHere = useWorkspaceSelector(
    (state) => chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID,
  )
  const changes = usage === "open" && isHere
  if (terminal.costLimit)
    return (
      <div
        className="workspace-turn-terminal"
        role="status"
        data-usage-stop={terminal.costLimit.scope}
      >
        <span className="workspace-turn-terminal-error">
          {costLimitWords(terminal.costLimit.scope)}
        </span>
        {changes ? (
          <button
            type="button"
            className="workspace-turn-terminal-action"
            onClick={() => openSettings("usage")}
          >
            Change limit
          </button>
        ) : null}
      </div>
    )
  return (
    <div
      className="workspace-turn-terminal"
      role="status"
      data-turn-terminal={terminal.status}
      {...(terminal.error === undefined ? {} : { "data-turn-error": terminal.error })}
    >
      <span className="workspace-turn-terminal-status">
        {terminalLabel(terminal.status)}
      </span>
      {terminal.error === undefined ? null : (
        <span className="workspace-turn-terminal-error">{terminal.error}</span>
      )}
    </div>
  )
}

function FailedRow({ sessionId, failed }: { sessionId: string; failed: RetryCaption }) {
  const dispatch = useWorkspaceDispatch()
  const resend = failed.resend
  return (
    <div
      className="workspace-unsent workspace-message-failed"
      role="status"
      {...(failed.phase === "unsent"
        ? { "data-message-not-sent": "" }
        : { "data-message-failed": failed.tries })}
      {...(failed.errors.length === 0 ? {} : { title: failed.errors.join("\n") })}
    >
      <span className="workspace-message-failed-word">{retryCaptionText(failed, 0)}</span>
      {resend === undefined ? null : (
        <>
          <span className="workspace-message-failed-dot" aria-hidden="true">
            ·
          </span>
          <button
            type="button"
            className="workspace-unsent-action"
            data-unsent-retry=""
            data-turn-resend=""
            onClick={() =>
              void dispatch(sendMessage({ sessionId, text: resend, initiator: "person" }))
            }
          >
            Send again
          </button>
        </>
      )}
    </div>
  )
}

/** A widget in a message: its card, whose pane opens beside this conversation. */
function MessageWidget({ sessionId, widget }: { sessionId: string; widget: WidgetRef }) {
  const host = useInlineWidgetHost(widget, sessionId)
  const openElsewhere = useWorkspaceSelector((state) =>
    selectWidgetOpenElsewhere(state, widget),
  )
  return <InlineWidget widget={widget} host={host} openElsewhere={openElsewhere} />
}

function useOpenImage(sessionId: string): ((image: OpenedImage) => void) | undefined {
  const dispatch = useWorkspaceDispatch()
  if (!sessionId) return undefined
  return (image) => dispatch(openView({ kind: "image", sessionId, image }))
}

function SentImages({
  sessionId,
  content,
}: {
  sessionId: string
  content: Readonly<MessageContent>
}) {
  const onOpen = useOpenImage(sessionId)
  return <MessageImages content={content} conversationId={sessionId} onOpen={onOpen} />
}

function Published({
  sessionId,
  files,
}: {
  sessionId: string
  files: readonly FilePart[]
}) {
  const onOpen = useOpenImage(sessionId)
  return <PublishedFiles conversationId={sessionId} files={files} onOpen={onOpen} />
}

/**
 * The images and files on a message this window sent and its conversation does not hold
 * yet, drawn from the bytes the window holds, as the tiles the conversation's
 * own reference will draw once it does (`MessageImages`).
 */
function LocalImages({
  sessionId,
  images,
}: {
  sessionId: string
  images: readonly DraftImage[]
}) {
  const onOpen = useOpenImage(sessionId)
  return (
    <ul
      aria-label={images.length === 1 ? "1 attachment" : `${images.length} attachments`}
      // The pasted copy, drawn until the conversation holds the message.
      data-local-images=""
      className="nessa-message-images m-0 flex list-none flex-wrap gap-1.5 p-0 [&:not(:first-child)]:mt-2"
    >
      {images.map((image) => (
        <li
          key={image.id}
          title={image.name}
          className="inline-flex"
          data-kind={image.kind}
        >
          {image.kind === "image" ? (
            <ChatAttachmentTile
              label={image.name}
              imageSrc={image.url}
              onOpen={
                onOpen
                  ? () =>
                      onOpen({
                        kind: "url",
                        name: image.name,
                        mimeType: image.mimeType,
                        size: image.size,
                        url: image.url,
                      })
                  : undefined
              }
            />
          ) : (
            <ChatAttachmentTile label={image.name} icon={<DesktopIcon name="file" />} />
          )}
        </li>
      ))}
    </ul>
  )
}

function SentWords({
  sessionId,
  message,
  link,
}: {
  sessionId: string
  message: TurnMessage
  link: ReactNode
}) {
  const [open, setOpen] = useKeptState("long:open", false)
  const id = useId()
  const written = message.agent ?? message.plugin ?? message.app
  const long =
    written !== undefined &&
    message.parts.some(
      (part) =>
        part.kind === "text" &&
        openingOf(quotedMessageOf(part.text)?.text ?? part.text) !== null,
    )
  return (
    <>
      <UserCaption
        message={message}
        fold={
          long
            ? {
                key: "fold",
                data: { "data-long-message": open ? "open" : "folded" },
                node: (
                  <CaptionDisclosure
                    open={open}
                    controls={id}
                    onToggle={() => setOpen((was) => !was)}
                  >
                    {open ? "Show less" : "Show all"}
                  </CaptionDisclosure>
                ),
              }
            : undefined
        }
      />
      <SentBody
        sessionId={sessionId}
        message={message}
        id={id}
        folded={long && !open}
        link={link}
      />
    </>
  )
}

function SentBody({
  sessionId,
  message,
  id,
  folded,
  link,
}: {
  sessionId: string
  message: TurnMessage
  id: string
  folded: boolean
  link: ReactNode
}) {
  const parts = message.parts.map((part) =>
    part.kind === "text"
      ? { part, quoted: quotedMessageOf(part.text) }
      : { part, quoted: null },
  )
  const passages = [
    ...(message.personWords ?? []).map(({ text }) => ({ quote: text, comment: "" })),
    ...parts.flatMap(({ quoted }) => quoted?.passages ?? []),
  ]
  const shown = parts.some(({ part, quoted }) =>
    part.kind === "text"
      ? (quoted ? quoted.text : part.text) !== ""
      : part.kind === "attachments",
  )
  return (
    <>
      {passages.length ? <SentQuoteChips passages={passages} /> : null}
      {shown || message.localImages?.length ? (
        <div id={id} className="workspace-bubble">
          {parts.map(({ part, quoted }, index) => {
            if (part.kind === "attachments")
              return (
                <SentImages key={index} sessionId={sessionId} content={part.content} />
              )
            if (part.kind !== "text") return null
            const sent = withoutTheTellingLine(quoted ? quoted.text : part.text)
            const whole = sent.text
            const text = folded ? (openingOf(whole) ?? whole) : whole
            return text ? (
              <p key={index}>
                <RichText text={text} keys={sent.names} />
              </p>
            ) : null
          })}
          {message.localImages?.length ? (
            <LocalImages sessionId={sessionId} images={message.localImages} />
          ) : null}
          {link}
        </div>
      ) : null}
    </>
  )
}
