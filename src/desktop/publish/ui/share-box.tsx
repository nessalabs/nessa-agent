import { useCallback, useEffect, useState } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import type { PublishSource } from "../application/ports"
import type { PageAccess } from "../model/page"
import { shareScreen } from "../model/share"
import { PageClash } from "./builders"
import { DeleteAnyPage } from "./delete-page"
import { FirstPublish } from "./first-publish"
import { LiveApp, LiveDoc } from "./live-page"
import { GoPrivate, GoPublic } from "./mode-ask"
import { ReadShown } from "./read-shown"
import { FrameCancel, ShareFrame } from "./share-frame"
import { NotPublished, PageStopped, Stop } from "./stops"
import { dropRefusal, type Sharing } from "./use-sharing"

export function ShareBox({
  source,
  sharing,
  name,
  onClose,
  onLeave,
}: {
  source: PublishSource
  sharing: Sharing
  name: string
  onClose: () => void
  onLeave?: () => void
}) {
  const sidebar = useSidebarView()
  const [asked, setAsked] = useState<PageAccess | null>(null)
  const [deleting, setDeleting] = useState<string | null>(null)
  const { read, reread } = sharing
  const [merging, setMerging] = useState(false)
  const settled = useCallback(() => setMerging(false), [])
  const close = useCallback(() => {
    dropRefusal(sharing)
    onClose()
  }, [sharing, onClose])
  const ask = (access: PageAccess) => {
    dropRefusal(sharing)
    setAsked(access)
  }
  const answered = useCallback(() => setAsked(null), [])
  const deleted = useCallback(() => {
    setDeleting(null)
    reread()
  }, [reread])
  const isLive = read.kind !== "read" || shareScreen(read.value).kind === "live"
  useEffect(() => {
    if (isLive) return
    setAsked(null)
    setMerging(false)
  }, [isLive])
  if (deleting !== null)
    return (
      <DeleteAnyPage
        source={source}
        pageId={deleting}
        onClose={() => setDeleting(null)}
        onDeleted={deleted}
      />
    )
  if (read.kind !== "read")
    return (
      <ShareFrame
        title={`Share ${name}`}
        onClose={close}
        footer={<FrameCancel label="Close" onClick={close} />}
      >
        <ReadShown read={read}>{() => null}</ReadShown>
      </ShareFrame>
    )
  const { people, clash } = read.value
  const screen = shareScreen(read.value)
  switch (screen.kind) {
    case "stop":
      return (
        <Stop
          source={source}
          gatewayId={screen.offer.artifact.gatewayId}
          stop={screen.stop}
          name={screen.offer.name}
          onClose={close}
          onDelete={setDeleting}
        />
      )
    case "first":
      return <FirstPublish sharing={sharing} offer={screen.offer} onClose={close} />
    case "down":
      return (
        <NotPublished
          sharing={sharing}
          page={screen.page}
          clash={clash}
          onClose={close}
        />
      )
    case "stopped":
      return <PageStopped page={screen.page} onClose={close} />
    case "live": {
      const { page } = screen
      if (asked === "public")
        return <GoPublic sharing={sharing} page={page} onDone={answered} />
      if (asked === "private")
        return (
          <GoPrivate sharing={sharing} page={page} people={people} onDone={answered} />
        )
      if (merging)
        return (
          <PageClash
            sharing={sharing}
            name={page.name}
            onClose={settled}
            onSettled={settled}
          />
        )
      const Live = page.kind === "app" ? LiveApp : LiveDoc
      return (
        <Live
          source={source}
          sharing={sharing}
          page={page}
          people={people}
          clash={clash}
          onAccess={ask}
          onMerge={() => {
            dropRefusal(sharing)
            setMerging(true)
          }}
          onClose={close}
          {...(sidebar
            ? {
                onSettings: () => {
                  close()
                  onLeave?.()
                  sidebar.dispatch({ type: "showLibrary", at: { page: page.pageId } })
                },
              }
            : {})}
        />
      )
    }
  }
}
