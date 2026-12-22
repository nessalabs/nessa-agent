import { useCallback, useState } from "react"
import { Share } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { refusalOf, useCloudSources } from "../../cloud"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import { shareLabel, type ShareLabel } from "../model/share"
import { ShareBoxSurface } from "./share-box-surface"
import { useSharing } from "./use-sharing"
import "./share-action.css"

const labels: Readonly<Record<ShareLabel, string>> = {
  publish: "Publish",
  update: "Update",
  share: "Share",
}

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
  const { read } = sharing
  if (read.kind === "reading") return null
  if (read.kind === "failed" && refusalOf(read.error).kind === "not_available")
    return null
  const standing = read.kind === "read" ? read.value.standing : undefined
  const label = standing ? shareLabel(standing) : "share"
  const isApp = standing?.kind === "page" && standing.page.kind === "app"
  const isLive = standing?.kind === "page" && standing.page.state === "live"
  return (
    <>
      {isApp && isLive ? (
        <span className="artifact-toolbar-note">
          <span className="publish-live">Live</span>
        </span>
      ) : null}
      <Button
        variant={label === "publish" ? "inverse" : "tinted"}
        size="28"
        className="publish-action"
        data-artifact-action="publish"
        aria-label={labels[label]}
        onClick={() => setOpen(true)}
      >
        <Share />
        <span>{labels[label]}</span>
      </Button>
      {open ? (
        <ShareBoxSurface
          source={source}
          sharing={sharing}
          name={name}
          onClose={close}
          onLeave={onLeave}
        />
      ) : null}
    </>
  )
}
