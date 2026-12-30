import type { ReactNode, Ref } from "react"
import { DiffCounts } from "@nessa-ui/react/diff-file"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import type { DesktopIconRole } from "../../ui/icons/icon-contract"
import { copyIcon, useCopy } from "../../ui/use-copy"
import type { CardPlace } from "../model/chat-card-place"
import type { CardRow, CheckMark } from "../model/card-rows"
import type { ChatPull } from "../model/chat-facts"
import "./chat-card.css"

export type ChatCardAct =
  | { readonly kind: "changes" }
  | { readonly kind: "connect"; readonly gateway: string }
  | { readonly kind: "file"; readonly file: string }
  | { readonly kind: "pull"; readonly url: string }

export interface ChatCardState {
  readonly words: string
  readonly needsYou: boolean
}

export function ChatCard({
  ref,
  id,
  title,
  state,
  question,
  rows,
  place,
  instant = false,
  onAct,
}: {
  ref?: Ref<HTMLDivElement>
  id?: string
  title: string
  state: ChatCardState | null
  question?: string
  rows: readonly CardRow[]
  place: CardPlace | null
  instant?: boolean
  onAct: (act: ChatCardAct) => void
}) {
  return (
    <PopoverSurface
      ref={ref}
      id={id}
      role="group"
      aria-label={`About ${title}`}
      className="chat-card"
      data-chat-card-surface={place ? "" : undefined}
      data-browser-card=""
      data-instant={instant || undefined}
      style={
        place
          ? { left: place.x, top: place.y, transformOrigin: place.origin }
          : { left: 0, top: 0, visibility: "hidden" }
      }
    >
      <div className="chat-card-top">
        <p className="chat-card-title">{title}</p>
        {state ? (
          <span className="chat-card-state" data-needs-you={state.needsYou || undefined}>
            {state.words}
          </span>
        ) : null}
        {question ? <p className="chat-card-question">{question}</p> : null}
      </div>
      {rows.map((row) => (
        <Row key={row.kind === "file" ? row.file : row.kind} row={row} onAct={onAct} />
      ))}
    </PopoverSurface>
  )
}

const pullIcons = {
  open: "pullRequest",
  draft: "pullRequestDraft",
  merged: "pullRequestMerged",
  closed: "pullRequest",
} as const satisfies Record<ChatPull["state"], DesktopIconRole>

function Row({ row, onAct }: { row: CardRow; onAct: (act: ChatCardAct) => void }) {
  switch (row.kind) {
    case "code":
      return (
        <Line
          kind="code"
          icon="branch"
          end={row.lines ? <DiffCounts {...row.lines} /> : null}
          over={row.branch ? <CopyBranch branch={row.branch} /> : null}
          onPress={() => onAct({ kind: "changes" })}
        >
          <span className="chat-card-quiet">{row.repository}</span>
          {row.branch ? (
            <>
              <span className="chat-card-slash"> / </span>
              {row.branch}
            </>
          ) : null}
        </Line>
      )
    case "changed":
      return (
        <Line
          kind="changed"
          icon="file"
          end={row.lines ? <DiffCounts {...row.lines} /> : null}
          onPress={() => onAct({ kind: "changes" })}
        >
          {row.words}
        </Line>
      )
    case "file":
      return (
        <Line
          kind="file"
          icon="file"
          onPress={() => onAct({ kind: "file", file: row.file })}
        >
          {row.name}
        </Line>
      )
    case "pull":
      return (
        <Line
          kind="pull"
          icon={pullIcons[row.state]}
          tone={row.state}
          end={row.mark ? <Checks mark={row.mark} /> : null}
          onPress={() => onAct({ kind: "pull", url: row.url })}
        >
          <span className="chat-card-quiet">{`#${row.number}`}</span> {row.words}
        </Line>
      )
    case "connect":
      return (
        <Line
          kind="connect"
          icon="pullRequest"
          onPress={() => onAct({ kind: "connect", gateway: row.gateway })}
        >
          Connect GitHub
        </Line>
      )
  }
}

function Line({
  kind,
  icon,
  tone,
  end,
  over,
  onPress,
  children,
}: {
  kind: CardRow["kind"]
  icon: DesktopIconRole
  tone?: ChatPull["state"]
  end?: ReactNode
  over?: ReactNode
  onPress: () => void
  children: ReactNode
}) {
  return (
    <div className="chat-card-row" data-chat-card-row={kind}>
      <button type="button" className="chat-card-open" onClick={onPress}>
        <DesktopIcon name={icon} size={16} data-tone={tone} aria-hidden="true" />
        <span className="chat-card-name">{children}</span>
        {end ? <span className="chat-card-end">{end}</span> : null}
      </button>
      {over}
    </div>
  )
}

function CopyBranch({ branch }: { branch: string }) {
  const copying = useCopy(branch)
  if (!copying) return null
  const { said, copy } = copying
  return (
    <IconButton
      className="chat-card-copy"
      icon={copyIcon(said)}
      size="sm"
      label={said === "copied" ? "Copied" : "Copy branch name"}
      onClick={copy}
    />
  )
}

const markWords = {
  failed: "Checks failed",
  passed: "Checks passed",
  running: "Checks running",
} as const

function Checks({ mark }: { mark: CheckMark }) {
  if (mark.kind === "counted")
    return (
      <>
        <span aria-label={`${mark.done} of ${mark.total} checks done`}>
          {mark.done}/{mark.total}
        </span>
        <Ring part={mark.done / mark.total} />
      </>
    )
  if (mark.kind === "running") return <Ring part={0} />
  return (
    <DesktopIcon
      name={mark.kind}
      size={14}
      data-tone={mark.kind}
      role="img"
      aria-label={markWords[mark.kind]}
    />
  )
}

function Ring({ part }: { part: number }) {
  return (
    <svg viewBox="0 0 14 14" width={14} height={14} aria-hidden="true">
      <circle className="chat-card-ring" cx="7" cy="7" r="5" />
      {part > 0 ? (
        <circle
          className="chat-card-ring-done"
          cx="7"
          cy="7"
          r="5"
          pathLength={1}
          strokeDasharray={`${part} 1`}
          transform="rotate(-90 7 7)"
        />
      ) : null}
    </svg>
  )
}
