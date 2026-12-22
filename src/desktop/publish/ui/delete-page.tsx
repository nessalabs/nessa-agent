import { useEffect } from "react"
import { Button } from "@nessa-ui/react/button"
import { refusalOf } from "../../cloud"
import { ArtifactGlyph } from "../../workspace/ui/artifacts/artifact-glyph"
import type { PublishSource } from "../application/ports"
import type { PageKind } from "../model/page"
import { SharingNote, isBusy, isMoving } from "./change-note"
import { linkText } from "./link-address"
import { ReadShown } from "./read-shown"
import { FrameCancel, ShareFrame } from "./share-frame"
import { dropRefusal, useSharing, type Sharing } from "./use-sharing"
import "./publish.css"

export function PageGlyph({ kind }: { kind: PageKind }) {
  return <ArtifactGlyph kind={kind === "app" ? "page" : "document"} />
}

interface DeleteProps {
  readonly pageId: string
  readonly onClose: () => void
  readonly onDeleted: () => void
}

export function DeleteAnyPage({
  source,
  ...props
}: DeleteProps & { source: PublishSource }) {
  const sharing = useSharing(source, { pageId: props.pageId })
  return <DeletePage sharing={sharing} {...props} />
}

export function DeletePage({
  sharing,
  pageId,
  onClose: onLeave,
  onDeleted,
}: DeleteProps & { sharing: Sharing }) {
  const onClose = () => {
    dropRefusal(sharing)
    onLeave()
  }
  const { read } = sharing
  const gone = read.kind === "failed" && refusalOf(read.error).kind === "gone"
  useEffect(() => {
    if (gone) onDeleted()
  }, [gone, onDeleted])
  if (gone) return null
  const shown = read.kind === "read" ? read.value : undefined
  const page = shown?.standing.kind === "page" ? shown.standing.page : undefined
  const here =
    shown?.people.filter((each) => each.here && each.role !== "owner").length ?? 0
  return (
    <ShareFrame
      title={page ? `Delete ${page.name}?` : "Delete this page?"}
      onClose={onClose}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={onClose} />
          <Button
            variant="destructive"
            size="30"

            disabled={!page || isBusy(sharing)}
            onClick={() => {
              if (page) sharing.send({ kind: "delete", pageId, over: page.change })
            }}
          >
            {isMoving(sharing) ? "Deleting…" : "Delete"}
          </Button>
        </>
      }
    >
      <ReadShown read={read}>
        {() =>
          page ? (
            <div className="publish-what">
              <PageGlyph kind={page.kind} />
              <span className="publish-row-text">
                <span className="publish-row-name">{page.name}</span>
                <small>{linkText(page.url)}</small>
              </span>
              {here > 0 ? <small>{here} here now</small> : null}
            </div>
          ) : null
        }
      </ReadShown>
      <p className="publish-lead">
        The link stops working for everyone, and what people added on the page is deleted.
        This can’t be undone.{" "}
        {!page
          ? ""
          : page.artifact
            ? "Your own copy stays in your Library."
            : "There is no copy of it on this computer."}
      </p>
      <SharingNote sharing={sharing} staleShown />
    </ShareFrame>
  )
}
