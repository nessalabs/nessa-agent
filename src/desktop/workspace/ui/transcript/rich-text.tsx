import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { reducedMotion } from "../../../adapters/motion-preference"
import { useMessageStreamText } from "@nessa-ui/react/message"
import type { ReplyFence, ReplyLink } from "@nessa-ui/react/reply-markdown"
import { AgentMarkdown, WithScreens } from "../../../../conversation"
import { chatIdsIn } from "../../model/chat-id"
import { inlineRuns } from "../../model/transcript"
import { runnableFence, runRequestBase } from "../../model/run-block"
import {
  useKeyNames,
  withNamesOutOfMaths,
  WithKeys,
  WithKnownKeys,
} from "../../../secrets"
import { isOwnAddress, placeAt } from "../../../model/chat-address"
import { ChatLink, ChatPill, useNamedChat, ProseChatId } from "./chat-pill"
import { RunBlock } from "./run-block"
import { useTerminalSource } from "../terminals/terminal-source"

function ProseCode({ children, ...rest }: React.ComponentProps<"code">) {
  const text = typeof children === "string" ? children.trim() : ""
  const named = useNamedChat(text)
  if (named) return <ChatPill sessionId={named.id} />
  if (/^\$\{?[A-Z][A-Z0-9_]*\}?$/.test(text)) return <CodeKey rest={rest} text={text} />
  return <code {...rest}>{children}</code>
}

function CodeKey({ text, rest }: { text: string; rest: React.ComponentProps<"code"> }) {
  const known = useKeyNames().has(text.replace(/[${}]/g, ""))
  return known ? <WithKnownKeys text={text} /> : <code {...rest}>{text}</code>
}

const proseComponents = { code: ProseCode }

function ownLink({ href, children }: ReplyLink) {
  if (!isOwnAddress(href)) return undefined
  const place = placeAt(href)
  return place === undefined ? (
    <>{children}</>
  ) : (
    <ChatLink {...place} address={href}>
      {children}
    </ChatLink>
  )
}

function chatIds(text: string): React.ReactNode[] {
  const out: React.ReactNode[] = []
  let at = 0
  for (const match of text.matchAll(chatIdsIn)) {
    const index = match.index ?? 0
    if (index > at) out.push(text.slice(at, index))
    out.push(<ProseChatId key={index} id={match[0]} />)
    at = index + match[0].length
  }
  if (at < text.length) out.push(text.slice(at))
  return out
}

function prose(text: string): React.ReactNode {
  const parts = chatIds(text).map((part, index) =>
    typeof part === "string" && part.includes("$") ? (
      <WithKnownKeys key={`keys-${index}`} text={part} />
    ) : (
      part
    ),
  )
  return parts.length === 1 && typeof parts[0] === "string" ? parts[0] : parts
}

const noKeys: ReadonlySet<string> = new Set()

export function RichText({
  text,
  keys = noKeys,
}: {
  text: string
  keys?: ReadonlySet<string>
}) {
  return (
    <>
      {inlineRuns(text).map((run, index) =>
        run.kind === "code" ? (
          <code key={index}>{run.text}</code>
        ) : run.kind === "strong" ? (
          <strong key={index}>{run.text}</strong>
        ) : (
          <WithKeys key={index} text={run.text} names={keys} />
        ),
      )}
    </>
  )
}

interface Runs {
  conversationId: string
  messageId: string
  part: number
}

function ProsePiece({
  text,
  streaming,
  piece,
  runs,
}: {
  text: string
  streaming: boolean
  piece: number
  runs: Runs | undefined
}) {
  const source = useTerminalSource()
  const keys = useKeyNames()
  const content = useMemo(() => withNamesOutOfMaths(text, keys), [text, keys])
  const conversationId = runs?.conversationId
  const messageId = runs?.messageId
  const part = runs?.part
  const renderFence = useCallback(
    (fence: ReplyFence) =>
      conversationId === undefined ||
      messageId === undefined ||
      part === undefined ||
      !runnableFence(fence.language) ? undefined : (
        <RunBlock
          fence={fence}
          conversationId={conversationId}
          base={runRequestBase(
            messageId,
            part,
            piece === 0 ? fence.at : `${piece}/${fence.at}`,
          )}
        />
      ),
    [conversationId, messageId, part, piece],
  )
  return (
    <AgentMarkdown
      className="workspace-prose text-inherit text-[length:inherit] leading-[inherit] tracking-[inherit]"
      streaming={streaming}
      components={proseComponents}
      renderText={prose}
      renderLink={ownLink}
      renderFence={source && runs ? renderFence : undefined}
    >
      {content}
    </AgentMarkdown>
  )
}

export function AgentProse({
  text,
  streaming = false,
  fresh = false,
  runs,
}: {
  text: string
  streaming?: boolean
  fresh?: boolean
  runs?: Runs
}) {
  const [begun, setBegun] = useState(!(streaming && fresh))
  useEffect(() => setBegun(true), [])
  const streamed = useRef(streaming)
  if (streaming) streamed.current = true
  const prefersReduced = reducedMotion()
  const paceActive = !prefersReduced && (streaming || streamed.current)
  const paced = useMessageStreamText(paceActive && begun ? text : "")
  const revealing =
    paceActive && (streaming || (streamed.current && paced.staticLength < text.length))
  return (
    <WithScreens
      text={revealing ? paced.text : text}
      isWriting={revealing}
      words={(words, isWriting, piece) => (
        <ProsePiece text={words} streaming={isWriting} piece={piece} runs={runs} />
      )}
    />
  )
}
