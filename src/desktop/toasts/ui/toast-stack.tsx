import { Button } from "@nessa-ui/react/button"
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { useClipboardWrite } from "../../../conversation"
import { IconButton } from "../../ui/icon-button"
import { STACKED, type ToastAction } from "../model/toasts"
import { DesktopIcon } from "../../ui/icons"
import { useLift } from "./use-lift"
import "../../ui/notice-card.css"
import "./toast-stack.css"

export interface ToastView {
  readonly id: string
  readonly mark?: "device"
  readonly title: string
  readonly body?: string
  readonly details?: string
  readonly copyLabel?: string
  readonly action?: ToastAction
  readonly repeats?: number
}

export function ToastStack({
  toasts,
  expanded,
  onPointer,
  onFocusWithin,
  onDismiss,
}: {
  toasts: readonly ToastView[]
  expanded: boolean
  onPointer: (over: boolean) => void
  onFocusWithin: (within: boolean) => void
  onDismiss: (id: string) => void
}) {
  const stack = useRef<HTMLElement>(null)
  const lift = useLift(stack, expanded)
  const list = useRef<HTMLOListElement>(null)
  const front = toasts.at(-1)?.id
  useLayoutEffect(() => {
    const element = list.current?.lastElementChild
    if (!(element instanceof HTMLElement) || !list.current) return
    const target = list.current
    const observer = new ResizeObserver(() =>
      target.style.setProperty("--toast-front-height", `${element.offsetHeight}px`),
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [front])
  return (
    <section
      ref={stack}
      className="desktop-toasts"
      aria-label="Notifications"
      data-toasts=""
      data-expanded={expanded ? "" : undefined}
      style={{ "--toast-lift": `${lift}px` } as React.CSSProperties}
      onPointerEnter={() => onPointer(true)}
      onPointerLeave={() => onPointer(false)}
      onFocus={() => onFocusWithin(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null))
          onFocusWithin(false)
      }}
    >
      <ol ref={list} className="desktop-toasts-list">
        {toasts.map((toast, index) => (
          <Toast
            key={toast.id}
            toast={toast}
            depth={toasts.length - 1 - index}
            onDismiss={() => onDismiss(toast.id)}
          />
        ))}
      </ol>
    </section>
  )
}

function Toast({
  toast,
  depth,
  onDismiss,
}: {
  toast: ToastView
  depth: number
  onDismiss: () => void
}) {
  const write = useClipboardWrite()
  const [copied, setCopied] = useState(false)
  useEffect(() => setCopied(false), [toast.details])
  return (
    <li
      className="desktop-toast desktop-notice desktop-popover"
      data-toast={toast.id}
      data-depth={depth}
      data-buried={depth >= STACKED ? "" : undefined}
      inert={depth >= STACKED}
      style={{ "--toast-depth": depth } as React.CSSProperties}
    >
      <span
        className="desktop-toast-mark desktop-notice-mark"
        data-mark={toast.mark}
        aria-hidden="true"
      >
        <DesktopIcon name={toast.mark ?? "failed"} size={16} />
      </span>
      <div className="desktop-notice-words" role="alert">
        <p className="desktop-notice-title">
          {toast.title}
          {toast.repeats ? (
            <span className="desktop-toast-repeats">{` ×${toast.repeats + 1}`}</span>
          ) : null}
        </p>
        {toast.body ? (
          <p className="desktop-notice-body desktop-toast-body">{toast.body}</p>
        ) : null}
      </div>
      {toast.action ? (
        <Button
          type="button"
          size="sm"
          onClick={() => {
            const action = toast.action
            onDismiss()
            action?.run()
          }}
          data-toast-action="next"
        >
          {toast.action.label}
        </Button>
      ) : toast.details && write ? (
        <IconButton
          className="desktop-toast-copy"
          icon={copied ? "check" : "copy"}
          label={copied ? "Copied" : (toast.copyLabel ?? "Copy details")}
          size="sm"
          tone="faint"
          onClick={() =>
            void write(toast.details ?? "").then(
              () => setCopied(true),
              () => setCopied(false),
            )
          }
          data-toast-action="copy"
        />
      ) : null}
      <IconButton
        className="desktop-toast-close"
        icon="close"
        label="Close"
        size="xs"
        shape="pill"
        onClick={onDismiss}
        data-toast-action="close"
        data-notice-dismiss=""
      />
    </li>
  )
}
