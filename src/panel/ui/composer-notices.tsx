import * as React from "react"

export function ComposerNotices({
  link,
  update,
  speech,
  attachments,
  session,
  conversation,
}: {
  link: React.ReactNode
  update: React.ReactNode
  speech: React.ReactNode
  attachments: React.ReactNode
  session: React.ReactNode
  conversation: React.ReactNode
}) {
  return (
    <div
      className="nessa-composer-notices focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      role="group"
      aria-label="Notices"
      tabIndex={0}
    >
      {link}
      {update}
      {speech}
      {attachments}
      {session}
      {conversation}
    </div>
  )
}
