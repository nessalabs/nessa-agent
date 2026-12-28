import { useLayoutEffect, useRef, type CSSProperties, type ReactNode } from "react"
import { useElapsed } from "../../clock"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon, type DesktopIconRole } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import type { BrowserNotice } from "./model/browser-notice"
import type { PageTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import "./browser-notices.css"

export const answerAfterMs = 500

export function BrowserNotices({
  tint,
  active = true,
  children,
}: {
  tint: PageTint
  active?: boolean
  children: ReactNode
}) {
  const { style, ...ink } = pageTintProps(tint)
  const place = useRef<HTMLDivElement>(null)
  const shown = useRef<{ line: Element | null; since: number }>({ line: null, since: 0 })
  const now = useElapsed()
  useLayoutEffect(() => {
    const element = place.current
    if (!element || !active) return
    const look = () => {
      const line = element.firstElementChild
      if (line !== shown.current.line) shown.current = { line, since: now() }
    }
    look()
    const watcher = new MutationObserver(look)
    watcher.observe(element, { childList: true })
    return () => {
      watcher.disconnect()
      shown.current = { line: null, since: 0 }
    }
  }, [active, now])
  return (
    <div
      ref={place}
      className="workspace-browser-notices"
      onClickCapture={(event) => {
        const { line, since } = shown.current
        if (line?.hasAttribute("data-asks") && now() - since < answerAfterMs) {
          event.preventDefault()
          event.stopPropagation()
        }
      }}
      {...ink}
      style={
        {
          ...style,
          ...(tint.kind === "tinted" ? { "--background": tint.color } : {}),
        } as CSSProperties
      }
    >
      {children}
    </div>
  )
}

export function NoticeBar({
  icon,
  role = "status",
  children,
  actions,
  onClose,
  asks = false,
}: {
  icon: DesktopIconRole
  role?: "status" | "alert"
  children: ReactNode
  actions?: ReactNode
  onClose?: () => void
  asks?: boolean
}) {
  return (
    <div className="workspace-browser-notice" data-asks={asks || undefined}>
      <DesktopIcon name={icon} />
      <span className="workspace-browser-notice-text" role={role}>
        {children}
      </span>
      {actions || onClose ? (
        <span className="workspace-browser-notice-actions">
          {actions}
          {onClose ? (
            <IconButton icon="close" label="Dismiss" size="sm" onClick={onClose} />
          ) : null}
        </span>
      ) : null}
    </div>
  )
}

export function NoticeAction({
  onClick,
  children,
}: {
  onClick: () => void
  children: ReactNode
}) {
  return (
    <Button variant="tinted" shape="pill" size="24" onClick={onClick}>
      {children}
    </Button>
  )
}

export function NoticeShown({
  notice,
  onOpenInBrowser,
  onClose,
}: {
  notice: BrowserNotice
  onOpenInBrowser: () => void
  onClose: () => void
}) {
  switch (notice.kind) {
    case "none":
      return null
    case "said":
      return (
        <NoticeBar icon="failed" role="alert" onClose={onClose}>
          {notice.message}
        </NoticeBar>
      )
    case "passkey":
      return (
        <NoticeBar
          icon="access"
          onClose={onClose}
          actions={
            <NoticeAction onClick={onOpenInBrowser}>Open in your browser</NoticeAction>
          }
        >
          Passkeys aren't available in this build.
        </NoticeBar>
      )
  }
}
