import { useCallback, useEffect, useId, useReducer, useRef, type ReactNode } from "react"
import { budgetRefusal } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { placeTooltip } from "../../model/tooltip-placement"
import { dollars, draftOf, limitDollars, microsOf } from "../model/cost"
import {
  closedLimitEditor,
  limitEditorReducer,
  type LimitChange,
} from "../model/limit-editor"
import {
  fullestOf,
  limitOf,
  limitPeriods,
  periodWords,
  resetText,
  type CostLimit,
  type LimitPeriod,
  type LimitScope,
} from "../model/limits"
import { limitRefusalText } from "./refusal-text"
import "./usage.css"

const periodLabels: Readonly<Record<LimitPeriod, string>> = {
  day: "A day",
  month: "A month",
}

export interface LimitEditor {
  readonly open: (scope: LimitScope, anchor: HTMLElement) => void
  readonly sending: boolean
  readonly element: ReactNode
}

export function useLimitEditor({
  limits,
  nameOf,
  onChange,
}: {
  limits: readonly CostLimit[]
  nameOf: (scope: LimitScope) => string
  onChange: (change: LimitChange) => Promise<void>
}): LimitEditor {
  const id = useId()
  const [state, dispatch] = useReducer(limitEditorReducer, closedLimitEditor)
  const panel = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const anchor = useRef<HTMLElement | null>(null)
  const sent = useRef(0)
  const latest = useRef(limits)
  latest.current = limits

  const place = useCallback(() => {
    const target = panel.current
    if (!target || !anchor.current?.isConnected) return
    const position = placeTooltip(
      anchor.current.getBoundingClientRect(),
      { width: target.offsetWidth, height: target.offsetHeight },
      { width: window.innerWidth, height: window.innerHeight },
      { prefer: "below", align: "end" },
    )
    const from = anchor.current.getBoundingClientRect()
    const start = from.left + from.width / 2 < window.innerWidth / 2
    target.style.left = `${start ? from.left : position.x}px`
    target.style.top = `${position.y}px`
    target.dataset.side = position.side
    target.dataset.align = start ? "start" : "end"
  }, [])

  const shown = state.kind !== "closed"
  const target = shown
    ? `${state.scope.kind}:${"id" in state.scope ? state.scope.id : ""}`
    : ""
  useEffect(() => {
    const surface = panel.current
    if (!surface) return
    const isOpen = surface.matches(":popover-open")
    if (shown && !isOpen) {
      surface.showPopover()
      place()
      const focus = () => {
        field.current?.focus({ preventScroll: true })
        field.current?.select()
      }
      focus()
      requestAnimationFrame(focus)
    }
    if (shown && isOpen) place()
    if (!shown && isOpen) surface.hidePopover()
  }, [shown, target, state.kind, place])

  useEffect(() => {
    const from = anchor.current
    if (!shown || !from) return
    from.dataset.limitOpen = ""
    return () => {
      delete from.dataset.limitOpen
    }
  }, [shown, target])

  useEffect(() => {
    if (!shown) return
    window.addEventListener("resize", place)
    document.addEventListener("scroll", place, true)
    return () => {
      window.removeEventListener("resize", place)
      document.removeEventListener("scroll", place, true)
    }
  }, [shown, place])

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const { seq } = state
    onChange(state.change).then(
      () => dispatch({ type: "settled", seq }),
      (error: unknown) => dispatch({ type: "refused", seq, code: budgetRefusal(error) }),
    )
  }, [state, onChange])

  const open = useCallback((scope: LimitScope, from: HTMLElement) => {
    anchor.current = from
    const current = fullestOf(latest.current, scope)
    dispatch({
      type: "open",
      scope,
      period: current?.period ?? "month",
      draft: current ? draftOf(current.limitMicros) : "",
    })
  }, [])

  const existing = shown ? limitOf(limits, state.scope, state.period) : undefined
  const sending = state.kind === "sending"
  const ready = shown && microsOf(state.draft) !== undefined && !sending
  const element = (
    <PopoverSurface
      ref={panel}
      id={id}
      popover="auto"
      role="dialog"
      aria-label={shown ? `Cost limit for ${nameOf(state.scope)}` : "Cost limit"}
      className="usage-editor"
      data-usage-editor=""
      onToggle={(event) => {
        if (event.newState === "open") return
        dispatch({ type: "cancel" })
        if (document.activeElement === document.body)
          anchor.current?.focus({ preventScroll: true })
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        panel.current?.hidePopover()
        anchor.current?.focus({ preventScroll: true })
      }}
    >
      {shown ? (
        <form
          onSubmit={(event) => {
            event.preventDefault()
            dispatch({ type: "save" })
          }}
        >
          <p className="usage-editor-name">{nameOf(state.scope)}</p>
          {existing ? (
            <p className="usage-editor-detail" data-usage-editor-detail="">
              {dollars(existing.spentMicros)} of {limitDollars(existing.limitMicros)}{" "}
              {periodWords[existing.period]} · {resetText(existing)}
            </p>
          ) : null}
          <label className="usage-editor-amount">
            <span aria-hidden="true">$</span>
            <Input
              ref={field}
              inputMode="decimal"
              autoComplete="off"
              placeholder="0"
              aria-label="Limit in dollars"
              value={state.draft}
              disabled={sending}
              onChange={(event) => dispatch({ type: "draft", draft: event.target.value })}
            />
          </label>
          <SegmentedControl
            className="usage-editor-period"
            aria-label="Resets"
            value={state.period}
            onValueChange={(next) => {
              const period = limitPeriods.find((each) => each === next)
              if (!period || period === state.period) return
              const other = limitOf(limits, state.scope, period)
              dispatch({
                type: "period",
                period,
                draft: other ? draftOf(other.limitMicros) : state.draft,
              })
            }}
          >
            {limitPeriods.map((period) => (
              <SegmentedControlOption key={period} value={period} disabled={sending}>
                {periodLabels[period]}
              </SegmentedControlOption>
            ))}
          </SegmentedControl>
          <p className="usage-editor-refusal" role="status">
            {state.kind === "editing" && state.refusal
              ? limitRefusalText(state.refusal)
              : null}
          </p>
          <div className="usage-editor-foot">
            {existing ? (
              <Button
                type="button"
                variant="plain"
                size="sm"
                className="usage-editor-remove"
                disabled={sending}
                onClick={() => dispatch({ type: "remove" })}
              >
                Remove limit
              </Button>
            ) : (
              <span />
            )}
            <Button type="submit" size="sm" disabled={!ready}>
              Save
            </Button>
          </div>
        </form>
      ) : null}
    </PopoverSurface>
  )
  return { open, sending, element }
}
