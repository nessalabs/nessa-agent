import { useCallback, useState } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import type { PublishSource } from "../application/ports"
import type { PageAccess } from "../model/page"
import { shareScreen } from "../model/share"
import { DeletePage } from "./delete-page"
import { FirstPublish } from "./first-publish"
import { LiveApp, LiveDoc } from "./live-page"
import { GoPrivate, GoPublic } from "./mode-ask"
import { ReadShown } from "./read-shown"
import { FrameCancel, ShareFrame } from "./share-frame"
import { NotPublished, PageStopped, Stop } from "./stops"
import type { Sharing } from "./use-sharing"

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
  const { read, change, dismiss, reread } = sharing
  const close = useCallback(() => {
    if (change.kind === "refused") dismiss()
    onClose()
  }, [change.kind, dismiss, onClose])
  const answered = useCallback(() => setAsked(null), [])
  const deleted = useCallback(() => {
    setDeleting(null)
    reread()
  }, [reread])
  if (deleting !== null)
    return (
      <DeletePage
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
  const { people } = read.value
  const screen = shareScreen(read.value)
  switch (screen.kind) {
    case "stop":
      return (
        <Stop
          source={source}
          stop={screen.stop}
          name={screen.offer.name}
          onClose={close}
          onDelete={setDeleting}
        />
      )
    case "first":
      return <FirstPublish sharing={sharing} offer={screen.offer} onClose={close} />
    case "down":
      return <NotPublished sharing={sharing} page={screen.page} onClose={close} />
    case "stopped":
      return <PageStopped page={screen.page} onClose={close} />
    case "clash":
    case "live": {
      const { page } = screen
      if (asked === "public")
        return <GoPublic sharing={sharing} page={page} onDone={answered} />
      if (asked === "private")
        return (
          <GoPrivate sharing={sharing} page={page} people={people} onDone={answered} />
        )
      const Live = page.kind === "app" ? LiveApp : LiveDoc
      return (
        <Live
          source={source}
          sharing={sharing}
          page={page}
          people={people}
          onAccess={setAsked}
          onClose={close}
          {...(sidebar
            ? {
                onSettings: () => {
                  close()
                  onLeave?.()
                  sidebar.dispatch({ type: "showLibrary", page: page.pageId })
                },
              }
            : {})}
        />
      )
    }
  }
}
