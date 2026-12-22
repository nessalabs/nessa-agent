import { useCallback, useRef, useState } from "react"
import { Share } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { refusalOf, useCloudSources, type CloudRefusalKind } from "../../cloud"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import { shareLabel, type ShareLabel } from "../model/share"
import { ShareBoxSurface } from "./share-box-surface"
import { ReturnFocus } from "./return-focus"
import { useSharing } from "./use-sharing"
import "./share-action.css"

const labels: Readonly<Record<ShareLabel, string>> = {
  publish: "Publish",
  update: "Update",
  share: "Share",
}

const nothingToShare: ReadonlySet<CloudRefusalKind> = new Set([
  "not_available",
  "not_publishable",
  "gone",
])

export interface ShareActionProps {
  readonly artifact: ArtifactRef
  readonly name: string
  readonly onLeave: () => void
}

export function ShareAction(props: ShareActionProps) {
  const { publish } = useCloudSources()
  return publish ? <PublishAction source={publish} {...props} /> : null
}

function PublishAction({
  source,
  artifact,
  name,
  onLeave,
}: ShareActionProps & { source: PublishSource }) {
  const sharing = useSharing(source, { artifact })
  const [open, setOpen] = useState(false)
  const close = useCallback(() => setOpen(false), [])
  const action = useRef<HTMLButtonElement>(null)
  const focusAction = useCallback(() => action.current?.focus(), [])
  const { read } = sharing
  if (read.kind === "reading") return null
  if (read.kind === "failed" && nothingToShare.has(refusalOf(read.error).kind))
    return null
  const standing = read.kind === "read" ? read.value.standing : undefined
  const label = standing ? shareLabel(standing) : "share"
  const isApp = standing?.kind === "page" && standing.page.kind === "app"
  const isLive = standing?.kind === "page" && standing.page.state === "live"
  return (
    <>
      {isApp && isLive ? (
        <span className="artifact-toolbar-note">
          <span className="publish-live" title="Live">
            Live
          </span>
        </span>
      ) : null}
      <Button
        variant={label === "publish" ? "inverse" : "tinted"}
        size="28"
        ref={action}
        className="publish-action"
        data-artifact-action="publish"
        aria-label={labels[label]}
        onClick={() => setOpen(true)}
      >
        <Share />
        <span>{labels[label]}</span>
      </Button>
      {open ? (
        <ReturnFocus value={focusAction}>
          <ShareBoxSurface
            source={source}
            sharing={sharing}
            name={name}
            onClose={close}
            onLeave={onLeave}
          />
        </ReturnFocus>
      ) : null}
    </>
  )
}
