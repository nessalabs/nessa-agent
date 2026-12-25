import type { CSSProperties, ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon, type DesktopIconRole } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import type { BrowserNotice } from "./model/browser-notice"
import type { PageTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import "./browser-notices.css"

export function BrowserNotices({
  tint,
  children,
}: {
  tint: PageTint
  children: ReactNode
}) {
  const { style, ...ink } = pageTintProps(tint)
  return (
    <div
      className="workspace-browser-notices"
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
}: {
  icon: DesktopIconRole
  role?: "status" | "alert"
  children: ReactNode
  actions?: ReactNode
  onClose?: () => void
}) {
  return (
    <div className="workspace-browser-notice">
      <DesktopIcon name={icon} />
      <span className="workspace-browser-notice-text" role={role}>
        {children}
      </span>
      {actions ? (
        <span className="workspace-browser-notice-actions">{actions}</span>
      ) : null}
      {onClose ? (
        <IconButton icon="close" label="Dismiss" size="sm" onClick={onClose} />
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
