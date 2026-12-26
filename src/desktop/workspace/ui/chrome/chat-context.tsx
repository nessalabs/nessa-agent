import { useId, type ReactNode } from "react"
import { conversationLeasePlace } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { formatFileSize } from "@nessa-ui/react/file-preview"
import { SavePublishedFile } from "../../../../conversation"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { openView, toggleChatContextSection } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChatContextFolded,
  selectMovesAway,
  selectRunsInTheCloud,
  selectTranscript,
} from "../../adapters/store/selectors"
import type { Transcript } from "../../model/transcript"
import { useNativePlugins } from "../../../widgets"
import { useAccessoryOpen } from "../../adapters/store/widget-hosts"
import { toDecide } from "../../model/decisions"
import { useDecisions } from "./decisions-source"
import { ChatPlaceRow } from "./chat-place"
import { ChangesSection } from "./changes-section"
import "./chat-context.css"

type SectionId = "environment" | "context" | "outputs"

export const outputsShown = 3

export function ChatContext({ sessionId }: { sessionId: string }) {
  const transcript = useWorkspaceSelector((state) => selectTranscript(state, sessionId))
  const shut = useWorkspaceSelector(selectChatContextFolded)
  const dispatch = useWorkspaceDispatch()
  const toggle = (id: SectionId) => dispatch(toggleChatContextSection({ sectionId: id }))
  return (
    <section className="chat-context" aria-label="Chat details" data-chat-context>
      <Section id="environment" label="Environment" shut={shut} onToggle={toggle}>
        <Environment sessionId={sessionId} transcript={transcript} />
      </Section>
      <ChangesSection sessionId={sessionId} />
      <Section id="context" label="Context" shut={shut} onToggle={toggle}>
        <ContextFacts transcript={transcript} />
        <PluginRows sessionId={sessionId} />
      </Section>
      <DecisionsRow sessionId={sessionId} />
      <Outputs
        sessionId={sessionId}
        transcript={transcript}
        shut={shut}
        onToggle={toggle}
      />
    </section>
  )
}

function DecisionsRow({ sessionId }: { sessionId: string }) {
  const read = useDecisions(sessionId)
  const dispatch = useWorkspaceDispatch()
  const decisions = read.state === "none" ? undefined : read.decisions
  if (read.state === "failed" && !decisions)
    return (
      <div className="chat-context-section" data-chat-context-section="decisions">
        <p className="chat-context-none" data-decisions-failed="">
          Decisions could not be read ·{" "}
          <Button variant="link" size="sm" onClick={read.retry}>
            Try again
          </Button>
        </p>
      </div>
    )
  if (!decisions || decisions.length === 0) return null
  const waiting = toDecide(decisions)
  return (
    <div className="chat-context-section" data-chat-context-section="decisions">
      <button
        type="button"
        className="chat-context-row chat-context-go"
        data-chat-context-open="decisions"
        onClick={() => dispatch(openView({ kind: "decisions", sessionId }))}
      >
        <DesktopIcon name="decision" size={16} aria-hidden="true" />
        <span className="chat-context-name">Decisions</span>
        {waiting > 0 ? (
          <span className="chat-context-waiting">{waiting} to decide</span>
        ) : (
          <span className="chat-context-trail">{decisions.length}</span>
        )}
        <DesktopIcon
          name="chevronRight"
          size={14}
          className="chat-context-chevron"
          aria-hidden="true"
        />
      </button>
    </div>
  )
}

function Outputs({
  sessionId,
  transcript,
  shut,
  onToggle,
}: {
  sessionId: string
  transcript: Transcript | undefined
  shut: readonly string[]
  onToggle: (id: SectionId) => void
}) {
  const dispatch = useWorkspaceDispatch()
  const published = transcript?.published ?? []
  const total = Math.max(transcript?.publishedTotal ?? 0, published.length)
  if (transcript?.publishedUnread)
    return (
      <Section id="outputs" label="Outputs" shut={shut} onToggle={onToggle}>
        <p className="chat-context-none">Files could not be read.</p>
      </Section>
    )
  if (total === 0) return null
  const open = (file?: string) => dispatch(openView({ kind: "outputs", sessionId, file }))
  return (
    <Section id="outputs" label="Outputs" count={total} shut={shut} onToggle={onToggle}>
      <ul className="chat-context-rows" aria-label="Published files">
        {publishedKeys(published)
          .slice(0, outputsShown)
          .map(({ file, key }) => (
            <li
              key={key}
              className="chat-context-row chat-context-output"
              data-output={key}
            >
              <button
                type="button"
                className="chat-context-output-open"
                title={file.title ?? file.name}
                onClick={() => open(key)}
              >
                <DesktopIcon name="file" size={16} aria-hidden="true" />
                <span className="chat-context-name">{file.title ?? file.name}</span>
                <span className="chat-context-trail">{formatFileSize(file.size)}</span>
              </button>
              <SavePublishedFile conversationId={sessionId} file={file} />
            </li>
          ))}
      </ul>
      {total > outputsShown ? (
        <button
          type="button"
          className="chat-context-row chat-context-go chat-context-all"
          data-chat-context-open="outputs"
          onClick={() => open(publishedKeys(published)[0]?.key)}
        >
          <span className="chat-context-name">View all {total}</span>
          <DesktopIcon
            name="chevronRight"
            size={14}
            className="chat-context-chevron"
            aria-hidden="true"
          />
        </button>
      ) : null}
    </Section>
  )
}

function Section({
  id,
  label,
  count,
  shut,
  onToggle,
  children,
}: {
  id: SectionId
  label: string
  count?: number
  shut: readonly string[]
  onToggle: (id: SectionId) => void
  children: ReactNode
}) {
  const body = useId()
  const open = !shut.includes(id)
  return (
    <div className="chat-context-section" data-chat-context-section={id} data-open={open}>
      <GroupHeader
        level={3}
        size="dense"
        tone="quiet"
        label={label}
        count={count}
        open={open}
        onOpenChange={() => onToggle(id)}
        controls={body}
      />
      {open ? (
        <div id={body} className="chat-context-body">
          {children}
        </div>
      ) : null}
    </div>
  )
}

function Row({
  icon,
  label,
  trail,
  title,
}: {
  icon: DesktopIconRole
  label: string
  trail?: string
  title?: string
}) {
  return (
    <div className="chat-context-row" title={title}>
      <DesktopIcon name={icon} size={16} aria-hidden="true" />
      <span className="chat-context-name">{label}</span>
      {trail ? <span className="chat-context-trail">{trail}</span> : null}
    </div>
  )
}

/**
 * What each widget plugin has for this chat, such as its subagents (ADR 326's
 * `SessionAccessory`): one row each, named by the plugin, holding the
 * plugin's own control, which opens its tab for this chat in the panel. A
 * plugin with nothing for this chat draws nothing, and its row is not shown
 * (`chat-context.css`).
 */
function PluginRows({ sessionId }: { sessionId: string }) {
  const plugins = useNativePlugins()
  const open = useAccessoryOpen(sessionId)
  return plugins.map(({ id, name, SessionAccessory }) =>
    SessionAccessory ? (
      <div key={id} className="chat-context-row chat-context-plugin" data-plugin={id}>
        <span className="chat-context-name">{name}</span>
        <span className="chat-context-plugin-accessory">
          <SessionAccessory sessionId={sessionId} openWidget={open} />
        </span>
      </div>
    ) : null,
  )
}

/** Where the agent runs, and the folder it works in there. */
function Environment({
  sessionId,
  transcript,
}: {
  sessionId: string
  transcript: Transcript | undefined
}) {
  const moves = useWorkspaceSelector((state) => selectMovesAway(state, sessionId))
  const isCopy = useWorkspaceSelector((state) => selectRunsInTheCloud(state, sessionId))
  const lease = transcript?.lease
  const place =
    lease && lease.state !== "unreadable" ? conversationLeasePlace(lease) : undefined
  const workspace = transcript?.runtime?.workspace
  if (!moves && !place && !workspace)
    return <p className="chat-context-none">Not started yet</p>
  return (
    <>
      {moves ? (
        <ChatPlaceRow sessionId={sessionId} folder={workspace} />
      ) : place ? (
        <Row icon="device" label={place} />
      ) : null}
      {workspace ? (
        <Row
          icon="folder"
          label={folderName(workspace)}
          trail={moves && isCopy ? "Its own copy" : workspace}
          title={workspace}
        />
      ) : null}
    </>
  )
}

/** The model the chat runs, and how much its catalog says it can hold. */
function ContextFacts({ transcript }: { transcript: Transcript | undefined }) {
  const runtime = transcript?.runtime
  if (!runtime) return <p className="chat-context-none">Not started yet</p>
  return (
    <Row
      icon="model"
      label={runtime.modelName}
      trail={`${tokens(runtime.contextWindowTokens)} context`}
    />
  )
}

/**
 * Each published file once, newest first, keyed by its name. The view lists
 * the newest record for each name (#1566), so a name is one file whose bytes
 * a republish replaces: its tab stays, and no window of records shifts a key.
 */
export function publishedKeys<T extends { artifactId: string }>(
  published: readonly T[],
): { file: T; key: string }[] {
  const keyed = new Map<string, { file: T; key: string }>()
  for (const file of published)
    if (!keyed.has(file.artifactId))
      keyed.set(file.artifactId, { file, key: file.artifactId })
  return [...keyed.values()]
}

/** The last part of a path, which is what people call a folder by. */
export function folderName(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean)
  return parts[parts.length - 1] ?? path
}

/** A token count as people say it: 200K, 1M. */
export function tokens(count: number): string {
  if (count >= 1_000_000) return `${trim(count / 1_000_000)}M`
  if (count >= 1_000) return `${trim(count / 1_000)}K`
  return String(count)
}

function trim(value: number): string {
  return value >= 10 ? String(Math.round(value)) : value.toFixed(1).replace(/\.0$/, "")
}
