import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { useClipboardWrite } from "../../conversation"
import { IconButton } from "./icon-button"
import { DesktopIcon } from "./icons"
import "./toast.css"

/** One failure as a toast shows it: a short title, an optional line, and the details Copy hands over. */
export interface ToastView {
  readonly id: string
  readonly title: string
  readonly body?: string
  readonly details?: string
  /** How many times the same failure came again while this one was showing. */
  readonly repeats?: number
}

/**
 * The window's failures, stacked in the bottom-right corner. The newest is in
 * front; older ones tuck behind it and fan out while the pointer is over the
 * stack. Each closes with its own close button.
 */
export function ToastStack({
  toasts,
  expanded,
  onExpanded,
  onDismiss,
}: {
  toasts: readonly ToastView[]
  expanded: boolean
  onExpanded: (expanded: boolean) => void
  onDismiss: (id: string) => void
}) {
  const list = useRef<HTMLOListElement>(null)
  const front = toasts.at(-1)?.id
  // Cards behind the front one take its height, so each peeks the same
  // sliver above it whatever its own words.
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
      className="desktop-toasts"
      aria-label="Notifications"
      data-toasts=""
      data-expanded={expanded ? "" : undefined}
      onPointerEnter={() => onExpanded(true)}
      onPointerLeave={() => onExpanded(false)}
      onFocus={() => onExpanded(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) onExpanded(false)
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
      className="desktop-toast desktop-popover"
      role="alert"
      data-toast={toast.id}
      data-depth={depth}
      style={{ "--toast-depth": depth } as React.CSSProperties}
    >
      <span className="desktop-toast-mark" aria-hidden="true">
        <DesktopIcon name="failed" size={16} />
      </span>
      <div className="desktop-toast-words">
        <p className="desktop-toast-title">
          {toast.title}
          {toast.repeats ? (
            <span className="desktop-toast-repeats">{` ×${toast.repeats + 1}`}</span>
          ) : null}
        </p>
        {toast.body ? <p className="desktop-toast-body">{toast.body}</p> : null}
      </div>
      {toast.details && write ? (
        <IconButton
          className="desktop-toast-copy"
          icon={copied ? "check" : "copy"}
          label={copied ? "Copied" : "Copy details"}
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
      <button
        type="button"
        className="desktop-toast-close"
        aria-label="Close"
        onClick={onDismiss}
        data-toast-action="close"
      >
        <DesktopIcon name="close" size={10} />
      </button>
    </li>
  )
}
