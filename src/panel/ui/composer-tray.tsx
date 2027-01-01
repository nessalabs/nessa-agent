import * as React from "react"
import { Check, ChevronLeft, ChevronRight, Plus } from "lucide-react"
import { ChatComposerAction } from "@nessa-ui/react/chat-composer"
import type { ApprovalMode, ApprovalModeChoice } from "../../conversation"

export interface TrayApproval {
  mode: ApprovalMode
  modes: readonly ApprovalModeChoice[]
  onChange: (mode: ApprovalMode) => void
  disabled?: boolean
  status?: string
}

type Page = "root" | "approval" | "confirm-full"

function moveBetweenRadios(event: React.KeyboardEvent<HTMLElement>) {
  const step =
    event.key === "ArrowDown" || event.key === "ArrowRight"
      ? 1
      : event.key === "ArrowUp" || event.key === "ArrowLeft"
        ? -1
        : 0
  if (!step && event.key !== "Home" && event.key !== "End") return
  const radios = [
    ...event.currentTarget.querySelectorAll<HTMLButtonElement>(
      "[role=radio]:not(:disabled)",
    ),
  ]
  if (!radios.length) return
  event.preventDefault()
  const at = radios.indexOf(document.activeElement as HTMLButtonElement)
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? radios.length - 1
        : (at + step + radios.length) % radios.length
  radios[next]?.focus()
}

export function approvalLabel(mode: ApprovalMode): string {
  switch (mode) {
    case "ask":
      return "Ask"
    case "auto":
      return "Auto"
    case "full":
      return "Full"
  }
}

const FULL_ACCESS_RISKS = [
  "Edits and deletes files without asking",
  "Runs any command, online too",
  "You only see it afterwards",
] as const

const FOCUS_RING =
  "outline-none focus-visible:[outline-style:solid] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"

const FOCUS_RING_OUTSIDE =
  "outline-none focus-visible:[outline-style:solid] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"

const ROW = `flex w-full items-center gap-3 rounded-[14px] px-3.5 py-3 text-start nessa-text-4 text-foreground transition-colors hover:bg-accent/70 focus-visible:bg-accent/70 disabled:pointer-events-none disabled:opacity-50 ${FOCUS_RING}`

const TRAY_EXIT_MS = 120

const BACK = `flex items-center gap-1 self-start rounded-[12px] px-2 py-2 nessa-text-3 text-muted-foreground transition-colors hover:text-foreground focus-visible:text-foreground ${FOCUS_RING}`

function useTrayPlacement(
  open: boolean,
  wrapper: React.RefObject<HTMLDivElement | null>,
  tray: React.RefObject<HTMLDivElement | null>,
) {
  const [placement, setPlacement] = React.useState<React.CSSProperties>()
  React.useLayoutEffect(() => {
    if (!open) return
    const own = wrapper.current
    if (!own) return
    const composer = own.closest<HTMLElement>('[data-slot="pill-composer"]')
    const row = own.closest<HTMLElement>('[data-slot="pill-composer-row"]')
    const panel = own.closest<HTMLElement>("[data-nessa-root]")
    const gap = 10
    const margin = 8
    const measure = () => {
      const top = panel ? panel.getBoundingClientRect().top : 0
      const needed = tray.current?.scrollHeight ?? 0
      const boxed = composer && composer.getClientRects().length > 0 ? composer : null
      const roomAbove = (element: HTMLElement) =>
        element.getBoundingClientRect().top - top - gap - margin
      const anchor =
        boxed && (!row || roomAbove(boxed) >= needed) ? boxed : (row ?? boxed)
      if (!anchor) return
      const from = own.getBoundingClientRect()
      const to = anchor.getBoundingClientRect()
      const originX = Math.round(from.left + from.width / 2 - to.left)
      const originY = Math.round(from.top + from.height / 2 - (to.top - gap))
      const next = {
        bottom: from.bottom - to.top + gap,
        left: to.left - from.left,
        width: Math.min(336, to.width),
        maxHeight: Math.max(120, roomAbove(anchor)),
        transformOrigin: `${originX}px calc(100% + ${originY}px)`,
      }
      setPlacement((previous) =>
        previous &&
        previous.bottom === next.bottom &&
        previous.left === next.left &&
        previous.width === next.width &&
        previous.maxHeight === next.maxHeight &&
        previous.transformOrigin === next.transformOrigin
          ? previous
          : next,
      )
    }
    measure()
    if (typeof ResizeObserver === "undefined") return
    const observer = new ResizeObserver(measure)
    for (const element of [own, composer, row, tray.current]) {
      if (element) observer.observe(element)
    }
    return () => observer.disconnect()
  }, [open, wrapper, tray])
  return placement
}

export function ComposerTray({
  disabled,
  onChoose,
  onSignOut,
  onAllowAccess,
  onOpenNessa,
  approval,
}: {
  disabled: boolean
  onChoose: () => void
  onSignOut?: () => void
  onAllowAccess?: (() => void) | undefined
  onOpenNessa?: () => void
  approval?: TrayApproval
}) {
  const [open, setOpen] = React.useState(false)
  const [page, setPage] = React.useState<Page>("root")
  const [focusKey, setFocusKey] = React.useState<string>()
  const root = React.useRef<HTMLDivElement>(null)
  const trigger = React.useRef<HTMLButtonElement>(null)
  const tray = React.useRef<HTMLDivElement>(null)
  const trayId = React.useId()
  const placement = useTrayPlacement(open, root, tray)
  const shown: Page = approval && approval.modes.length > 1 ? page : "root"

  const go = React.useCallback((next: Page, focus?: string) => {
    setPage(next)
    setFocusKey(focus)
  }, [])

  const [leaving, setLeaving] = React.useState(false)
  const [pointerFocus, setPointerFocus] = React.useState(false)
  const close = React.useCallback(
    (returnFocus: boolean) => {
      if (open) setLeaving(true)
      setOpen(false)
      if (returnFocus) trigger.current?.focus()
    },
    [open],
  )
  const openTray = React.useCallback(() => {
    setLeaving(false)
    setPage("root")
    setFocusKey(undefined)
    setOpen(true)
  }, [])
  React.useEffect(() => {
    if (open || !leaving) return
    const done = setTimeout(() => setLeaving(false), TRAY_EXIT_MS)
    return () => clearTimeout(done)
  }, [open, leaving])

  React.useEffect(() => {
    if (!open) return
    const target =
      (focusKey &&
        tray.current?.querySelector<HTMLElement>(
          `[data-tray-focus="${focusKey}"]:not(:disabled)`,
        )) ||
      tray.current?.querySelector<HTMLElement>("button:not(:disabled)")
    target?.focus()
  }, [open, shown, focusKey])

  React.useEffect(() => {
    if (!open) return
    const away = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) close(false)
    }
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return
      event.preventDefault()
      if (shown === "confirm-full") go("approval", "mode-full")
      else if (shown === "approval") go("root", "approval-row")
      else close(true)
    }
    document.addEventListener("pointerdown", away)
    document.addEventListener("keydown", escape)
    return () => {
      document.removeEventListener("pointerdown", away)
      document.removeEventListener("keydown", escape)
    }
  }, [open, shown, close, go])

  const hasMoreOptions = Boolean(onSignOut || onAllowAccess || onOpenNessa || approval)
  const label = hasMoreOptions ? "More options" : "Add attachment"
  return (
    <div
      ref={root}
      className="relative flex shrink-0"
      data-pointer-focus={pointerFocus ? "" : undefined}
      onPointerDown={() => setPointerFocus(true)}
      onKeyDown={() => setPointerFocus(false)}
      onBlur={(event) => {
        const next = event.relatedTarget as Node | null
        if (!next || root.current?.contains(next)) return
        setPointerFocus(false)
        if (open) close(false)
      }}
    >
      <ChatComposerAction
        ref={trigger}
        data-composer-tray-trigger=""
        className="nessa-composer-control"
        aria-label={label}
        title={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? trayId : undefined}
        disabled={disabled && !hasMoreOptions}
        onClick={() => (open ? close(false) : openTray())}
      >
        <Plus
          aria-hidden="true"
          data-slot="composer-tray-plus"
          className="transition-transform duration-200 motion-reduce:transition-none"
          style={{ transform: open ? "rotate(45deg)" : undefined }}
        />
      </ChatComposerAction>
      {open || leaving ? (
        <div
          ref={tray}
          id={open ? trayId : undefined}
          role={open ? "dialog" : undefined}
          aria-label={open ? "Composer options" : undefined}
          aria-hidden={open ? undefined : true}
          inert={!open}
          data-leaving={open ? undefined : ""}
          style={placement}
          className="nessa-composer-tray absolute bottom-[calc(100%+10px)] left-0 z-50 w-[21rem] overflow-x-hidden overflow-y-auto overscroll-contain rounded-[22px] border border-border/60 bg-popover p-1.5 text-popover-foreground shadow-xl"
        >
          {shown === "root" ? (
            <div key="root" className="nessa-composer-tray-page flex flex-col">
              <button
                type="button"
                className={ROW}
                disabled={disabled}
                onClick={() => {
                  close(true)
                  onChoose()
                }}
              >
                <span className="flex-1">Add files</span>
              </button>
              {approval && approval.modes.length > 1 ? (
                <button
                  type="button"
                  data-tray-focus="approval-row"
                  className={ROW}
                  disabled={approval.disabled}
                  onClick={() => go("approval", `mode-${approval.mode}`)}
                >
                  <span className="flex flex-1 flex-col">
                    <span>Tool approval</span>
                    {approval.status ? (
                      <span className="nessa-text-2 text-muted-foreground">
                        {approval.status}
                      </span>
                    ) : null}
                  </span>
                  <span
                    className={
                      approval.mode === "full"
                        ? "text-destructive"
                        : "text-muted-foreground"
                    }
                  >
                    {approvalLabel(approval.mode)}
                  </span>
                  <ChevronRight
                    aria-hidden="true"
                    className="size-4 text-muted-foreground"
                  />
                </button>
              ) : null}
              {onAllowAccess ? (
                <button
                  type="button"
                  className={ROW}
                  onClick={() => {
                    close(true)
                    onAllowAccess()
                  }}
                >
                  <span className="flex-1">Allow Mac access</span>
                </button>
              ) : null}
              {onOpenNessa ? (
                <button
                  type="button"
                  className={ROW}
                  onClick={() => {
                    close(true)
                    onOpenNessa()
                  }}
                >
                  <span className="flex-1">Open Nessa app</span>
                </button>
              ) : null}
              {onSignOut ? (
                <button
                  type="button"
                  className={ROW}
                  onClick={() => {
                    close(true)
                    onSignOut()
                  }}
                >
                  <span className="flex-1">Sign out</span>
                </button>
              ) : null}
            </div>
          ) : shown === "approval" && approval ? (
            <div key="approval" className="nessa-composer-tray-page flex flex-col">
              <button
                type="button"
                aria-label="Back from Tool approval"
                onClick={() => go("root", "approval-row")}
                className={BACK}
              >
                <ChevronLeft aria-hidden="true" className="size-4" />
                Tool approval
              </button>
              <div
                role="radiogroup"
                aria-label="Tool approval"
                className="flex flex-col"
                onKeyDown={moveBetweenRadios}
              >
                {approval.modes.map((choice) => {
                  const chosen = approval.mode === choice.id
                  return (
                    <button
                      key={choice.id}
                      type="button"
                      role="radio"
                      aria-checked={chosen}
                      aria-labelledby={`${trayId}-${choice.id}-name`}
                      data-tray-focus={`mode-${choice.id}`}
                      tabIndex={chosen ? 0 : -1}
                      disabled={approval.disabled}
                      className={ROW}
                      onClick={() => {
                        if (choice.id === "full" && !chosen) {
                          go("confirm-full", "cancel")
                          return
                        }
                        go("root", "approval-row")
                        if (!chosen) approval.onChange(choice.id)
                      }}
                    >
                      <span
                        id={`${trayId}-${choice.id}-name`}
                        className={`flex-1 ${choice.id === "full" ? "text-destructive" : ""}`}
                      >
                        {approvalLabel(choice.id)}
                      </span>
                      {chosen ? (
                        <Check aria-hidden="true" className="size-4 text-foreground" />
                      ) : null}
                    </button>
                  )
                })}
              </div>
            </div>
          ) : shown === "confirm-full" && approval ? (
            <div
              key="confirm-full"
              role="alertdialog"
              aria-labelledby={`${trayId}-full-title`}
              aria-describedby={`${trayId}-full-risks`}
              className="nessa-composer-tray-page flex flex-col gap-3 p-2"
            >
              <p
                id={`${trayId}-full-title`}
                className="m-0 px-1.5 pt-1 nessa-text-5 font-semibold text-foreground"
              >
                Turn on full access?
              </p>
              <ul
                id={`${trayId}-full-risks`}
                role="list"
                className="m-0 flex flex-col gap-2 rounded-[16px] border border-destructive/25 bg-destructive/10 px-4 py-3 nessa-text-3 text-foreground"
              >
                {FULL_ACCESS_RISKS.map((risk) => (
                  <li key={risk} className="flex list-none items-center gap-2.5">
                    <span
                      aria-hidden="true"
                      className="size-1.5 shrink-0 rounded-full bg-destructive"
                    />
                    {risk}
                  </li>
                ))}
              </ul>
              <div className="flex gap-2">
                <button
                  type="button"
                  data-tray-focus="cancel"
                  onClick={() => go("approval", "mode-full")}
                  className={`flex-1 whitespace-nowrap rounded-full bg-muted px-4 py-2.5 nessa-text-4 font-medium text-foreground transition-colors hover:bg-accent focus-visible:bg-accent ${FOCUS_RING_OUTSIDE}`}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={approval.disabled}
                  onClick={() => {
                    go("root", "approval-row")
                    approval.onChange("full")
                  }}
                  className={`flex-1 whitespace-nowrap rounded-full bg-destructive px-4 py-2.5 nessa-text-4 font-medium text-destructive-foreground transition-opacity hover:opacity-90 disabled:pointer-events-none disabled:opacity-50 ${FOCUS_RING_OUTSIDE}`}
                >
                  Turn on
                </button>
              </div>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
