/**
 * A shell fence in a reply, with a Run button under it. Run starts the
 * command in a new terminal in the conversation's folder, on the agent's
 * machine, and its output shows here as one real grid: a terminal icon
 * opens that terminal in a pane beside the chat, a stop icon sends Control-C. When it ends
 * the bar says `exit N · duration` and offers Run again. Only the person
 * runs a block: agents never press Run and never read a terminal
 * (`docs/design/terminals.md`).
 *
 * The fence, its bar and its output are one card. The output folds away
 * from the bar: a run that ended well before this block was drawn starts
 * folded, one that runs, fails, or ends while watched stays open. An
 * ended run's box stops at its last printed row. While a pane shows the
 * run, the output is read there and this one stays folded.
 */
import type * as React from "react"
import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { CodeBlock } from "@nessa-ui/react/code-block"
import type { ReplyFence } from "@nessa-ui/react/reply-markdown"
import {
  terminalOpenFailureReason,
  terminalOpenFailureWords,
  type TerminalOpenFailure,
} from "../../model/terminal"
import {
  interruptTerminal,
  openTerminalBeside,
  runInConversation,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTerminalShown } from "../../adapters/store/selectors"
import {
  latestRun,
  nextRunBox,
  runCommand,
  runEndWords,
  runRequestId,
  type RunBox,
} from "../../model/run-block"
import { DesktopIcon } from "../../../ui/icons"
import { IconButton } from "../../../ui/icon-button"
import { TerminalView } from "../terminals/terminal-view"
import "./run-block.css"

/** The grid a Run opens at, before its view measures the box it has. */
const runFit = { cols: 100, rows: 10 }

const failureWords: Record<TerminalOpenFailure | "too-long" | "empty", string> = {
  ...terminalOpenFailureWords,
  "too-long": "This is too long to run. Copy it into a terminal instead.",
  empty: "There's nothing to run here.",
}

export const RunBlock = memo(function RunBlock({
  fence,
  conversationId,
  base,
}: {
  fence: ReplyFence
  conversationId: string
  /** The request id its runs share (`runRequestBase`). */
  base: string
}) {
  const dispatch = useWorkspaceDispatch()
  const run = useWorkspaceSelector((state) =>
    latestRun(state.workspace.terminals, conversationId, base),
  )
  const [starting, setStarting] = useState(false)
  const [failure, setFailure] = useState<keyof typeof failureWords | null>(null)
  const start = useCallback(() => {
    const planned = runCommand(fence.code, fence.language)
    if ("refused" in planned) {
      setFailure(planned.refused)
      return
    }
    setFailure(null)
    setStarting(true)
    dispatch(
      runInConversation({
        conversationId,
        command: planned.command,
        requestId: runRequestId(base, crypto.randomUUID()),
        fit: runFit,
      }),
    )
      .catch((error: unknown) => {
        setFailure(terminalOpenFailureReason(error))
      })
      .finally(() => setStarting(false))
  }, [dispatch, conversationId, base, fence.code, fence.language])
  const running = run?.state === "running"
  const ended = run ? runEndWords(run) : undefined
  // Folded by the person; until they choose, by how the run stands when drawn.
  const [folded, setFolded] = useState<boolean | null>(null)
  const seenRunning = useRef(false)
  if (running) seenRunning.current = true
  // Shown in a pane, the run is read there: a second, scaled copy here helps no one.
  const inPane = useWorkspaceSelector((state) =>
    run ? selectTerminalShown(state, run.id) !== null : false,
  )
  const shut =
    inPane ||
    (folded ?? (run?.state === "exited" && run.exitStatus === 0 && !seenRunning.current))
  useEffect(() => setFolded(null), [run?.id])
  const output = useRef<HTMLDivElement>(null)
  const [box, setBox] = useState<RunBox>("printed")
  const block = useRef<HTMLDivElement>(null)
  const pointerInChat = usePointerInChat(block, running || box === "whole")
  const nextBox = nextRunBox(box, { running, shut, pointerInChat })
  if (nextBox !== box) setBox(nextBox)
  const printed = usePrintedHeight(output, run?.id, nextBox === "whole", shut)
  return (
    <div
      ref={block}
      className="workspace-run-block"
      data-run-block
      data-run-state={run ? run.state : "idle"}
    >
      <CodeBlock code={fence.code} language={fence.language} />
      <div className="workspace-run-bar">
        {run && !inPane ? (
          <IconButton
            icon={shut ? "chevronRight" : "chevronDown"}
            label={shut ? "Show Output" : "Hide Output"}
            size="sm"
            aria-expanded={!shut}
            data-run-fold
            onClick={() => setFolded(!shut)}
          />
        ) : null}
        {running ? (
          <span className="workspace-run-status">Running</span>
        ) : (
          <Button
            variant="tinted"
            shape="pill"
            size="24"
            disabled={starting}
            onClick={start}
            data-run-button
          >
            <DesktopIcon name="resume" size={12} aria-hidden />
            {run ? "Run again" : "Run"}
          </Button>
        )}
        {ended ? (
          <span
            className="workspace-run-status"
            data-run-exit={run?.exitStatus ?? ""}
            data-failed={(run?.exitStatus ?? 0) !== 0 || undefined}
          >
            {ended}
          </span>
        ) : null}
        {failure ? (
          <span className="workspace-run-failure" role="status">
            {failureWords[failure]}
          </span>
        ) : null}
        <span className="workspace-run-spacer" />
        {running ? (
          <IconButton
            icon="stop"
            label="Stop"
            onClick={() => dispatch(interruptTerminal(run.id))}
          />
        ) : null}
        {run ? (
          <IconButton
            icon="terminal"
            label="Open Beside"
            onClick={() => dispatch(openTerminalBeside({ terminalId: run.id }))}
          />
        ) : null}
      </div>
      {run && !shut ? (
        <div
          ref={output}
          className="workspace-run-output"
          data-run-output
          style={
            printed === null
              ? undefined
              : ({ "--run-printed": `${printed}px` } as React.CSSProperties)
          }
        >
          <TerminalView
            terminalId={run.id}
            label={`Output of ${run.title}`}
            scrollsHistory="focused"
          />
        </div>
      ) : null}
    </div>
  )
})

/**
 * How far down an ended run printed, in pixels from the top of its grid to
 * the bottom of its last row with anything on it, so its box stops there;
 * none while it runs, when the box keeps its full height. The terminal
 * keeps its full grid inside: only the box is shorter, so nothing refits.
 */
function usePrintedHeight(
  box: React.RefObject<HTMLDivElement | null>,
  runId: string | undefined,
  whole: boolean,
  shut: boolean,
): number | null {
  const [height, setHeight] = useState<number | null>(null)
  useLayoutEffect(() => {
    if (whole || shut || !runId) {
      setHeight(null)
      return
    }
    let frame = 0
    const measure = () => {
      const grid = box.current?.querySelector('[data-slot="terminal-grid"]')
      const rows = [...(grid?.querySelectorAll('[data-slot="terminal-row"]') ?? [])]
      const last = rows.filter((row) => (row.textContent ?? "").trim()).at(-1)
      if (!grid || !last) {
        frame = requestAnimationFrame(measure)
        return
      }
      const bottom =
        last.getBoundingClientRect().bottom - grid.getBoundingClientRect().top
      // A scaled grid draws smaller than its box: the box is measured as drawn.
      setHeight(Math.ceil(bottom))
    }
    measure()
    return () => cancelAnimationFrame(frame)
  }, [box, runId, whole, shut])
  return height
}

const chatSurfaces = ".workspace-transcript, .agents-peek"

function usePointerInChat(
  block: React.RefObject<HTMLElement | null>,
  watching: boolean,
): boolean {
  const [inside, setInside] = useState(false)
  useLayoutEffect(() => {
    const chat = block.current?.closest(chatSurfaces)
    if (!watching || !chat) return
    const isIn = (at: EventTarget | null) => at instanceof Node && chat.contains(at)
    const moved = (event: PointerEvent) => setInside(isIn(event.target))
    const left = (event: PointerEvent) => setInside(isIn(event.relatedTarget))
    const options = { capture: true, passive: true }
    setInside(chat.matches(":hover"))
    document.addEventListener("pointermove", moved, options)
    document.addEventListener("pointerout", left, options)
    return () => {
      document.removeEventListener("pointermove", moved, options)
      document.removeEventListener("pointerout", left, options)
    }
  }, [block, watching])
  return inside
}
