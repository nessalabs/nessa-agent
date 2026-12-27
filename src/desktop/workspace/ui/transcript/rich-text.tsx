import { useCallback, useEffect, useRef, useState } from "react"
import { reducedMotion } from "../../../adapters/motion-preference"
import { useMessageStreamText } from "@nessa-ui/react/message"
import type { ReplyFence, ReplyLink } from "@nessa-ui/react/reply-markdown"
import { AgentMarkdown } from "../../../../conversation"
import { chatIdsIn } from "../../model/chat-id"
import { inlineRuns } from "../../model/transcript"
import { runnableFence, runRequestBase } from "../../model/run-block"
import {
  useKeyNames,
  withNamesOutOfMaths,
  WithKeys,
  WithKnownKeys,
} from "../../../secrets"
import { chatAt, isOwnAddress } from "../../../model/chat-address"
import { parseQualifiedId } from "../../model/gateway-id"
import { ChatLink, ChatPill, useNamedChat, WrittenOn } from "./chat-pill"
import { RunBlock } from "./run-block"
import { useTerminalSource } from "../terminals/terminal-source"

/**
 * Inline code an agent wrote. The id of a chat this window has is that chat,
 * as a pill (`ChatPill`); anything else is code, as the renderer draws it.
 * Fenced code never reaches here: `ReplyMarkdown` draws it as a code block.
 */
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

/** A chat id written as plain text: that chat's pill when the window has it, else the id. */
function ProseChatId({ id }: { id: string }) {
  const named = useNamedChat(id)
  return named ? <ChatPill sessionId={named.id} /> : <>{id}</>
}

const proseComponents = { code: ProseCode }

function ownLink({ href, children }: ReplyLink) {
  if (!isOwnAddress(href)) return undefined
  const chatId = chatAt(href)
  return chatId === undefined ? (
    <>{children}</>
  ) : (
    <ChatLink chatId={chatId} address={href}>
      {children}
    </ChatLink>
  )
}

/**
 * Each whole id in a run of the reply's prose — `ReplyMarkdown` never hands
 * over text inside code or a link — set apart as `ProseChatId`, which draws
 * that chat's pill when the window has it, and the same text when not.
 */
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

/**
 * A line the window wrote itself — the person's words in their bubble, an
 * item of a sample list — with its `code` and **strong** runs drawn as such.
 * Not for what an agent wrote: that is Markdown (`AgentProse`).
 */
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

/**
 * What an agent wrote, as Markdown: paragraphs, line breaks, headings, lists,
 * links, inline code and fenced code — drawn by the design system's
 * `ReplyMarkdown`, the same renderer the panel draws a reply with
 * (`src/conversation/ui/transcript.tsx`). It parses with Words, which keeps
 * the blocks it has finished, so each streamed chunk parses only the reply's
 * tail. Its text keeps the transcript's own size, leading and colour; only
 * its block structure comes from the component. A link is a plain
 * `<a href>`, which the host hands to the person's browser rather than
 * navigating the window (`src-tauri/src/links.rs`); `ReplyMarkdown` draws no
 * raw HTML and no unsafe address, so the agent cannot author a `target`, a
 * `download` or a script.
 */
export function AgentProse({
  text,
  streaming = false,
  fresh = false,
  runs,
}: {
  text: string
  /** Its turn is still writing it (`TurnMessage.working`). */
  streaming?: boolean
  /** It has only now appeared in this view (`Message`'s `isNew`). */
  fresh?: boolean
  /**
   * Where it was said, so its shell fences can be run (`RunBlock`): the
   * conversation, the message and which of its parts. None draws them as
   * plain code.
   */
  runs?: { conversationId: string; messageId: string; part: number }
}) {
  // While it is written, the kit's pacing releases bursty chunks as one
  // steady reveal and `ReplyMarkdown` fades each new word in, so words
  // arrive in place rather than in jumps — the same reveal the panel's
  // replies have. Text already there when it mounts (a saved reply) shows at
  // once, and so does a reply already under way when it is opened (another
  // pane, a peek): only words this view has not shown yet are revealed. A
  // reply is drawn once it has words, so one that has only now appeared
  // starts from nothing and its first chunk arrives like every other.
  const [begun, setBegun] = useState(!(streaming && fresh))
  useEffect(() => setBegun(true), [])
  const paced = useMessageStreamText(begun ? text : "")
  // Revealing until every word has finished fading in, not merely appeared:
  // `done` is a frame behind a chunk that lands with the turn's end, and
  // switching off mid-fade would set the last words down at once. The
  // window's own reduced motion (not only the system's) sets them down.
  // A reply never seen being written is set down as it is.
  const streamed = useRef(streaming)
  if (streaming) streamed.current = true
  const revealing =
    !reducedMotion() &&
    (streaming || (streamed.current && paced.staticLength < text.length))
  const source = useTerminalSource()
  const keys = useKeyNames()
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
          base={runRequestBase(messageId, part, fence.at)}
        />
      ),
    [conversationId, messageId, part],
  )
  return (
    <WrittenOn value={parseQualifiedId(conversationId ?? "").gatewayId}>
      <AgentMarkdown
        className="workspace-prose text-inherit text-[length:inherit] leading-[inherit] tracking-[inherit]"
        streaming={revealing}
        components={proseComponents}
        renderText={prose}
        renderLink={ownLink}
        renderFence={source && runs ? renderFence : undefined}
      >
        {withNamesOutOfMaths(revealing ? paced.text : text, keys)}
      </AgentMarkdown>
    </WrittenOn>
  )
}
