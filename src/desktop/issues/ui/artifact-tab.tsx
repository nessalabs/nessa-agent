import { useCallback, useEffect, type ReactNode } from "react"
import { IconButton } from "../../ui/icon-button"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { selectSession } from "../../workspace/adapters/store/selectors"
import { artifactPageWidth } from "../../workspace/adapters/storage/artifact-preferences"
import { artifactKindOf, artifactTitleOf } from "../../workspace/model/artifacts"
import type { ArtifactChoices } from "../../workspace/model/chat-details"
import type { FilePart } from "../../workspace/model/transcript"
import { ArtifactDocument } from "../../workspace/ui/artifacts/artifact-document"
import { ArtifactGlyph } from "../../workspace/ui/artifacts/artifact-glyph"
import { useArtifactKey, useMarkOpened } from "../../workspace/ui/artifacts/use-artifact"
import { issuesActions } from "../adapters/store/issues-store"
import { hideArtifactChat, holdsChat } from "../adapters/store/project-tabs-commands"
import { hasNewChat, type ArtifactTab } from "../model/project-tabs"
import "./artifact-tab.css"

export default function ArtifactTabPage({
  space,
  tab,
  panes,
}: {
  space: string
  tab: ArtifactTab
  panes: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const { gatewayId, file } = tab
  const { artifactId } = file
  const beside = tab.chat.sessionId
  const listed = useWorkspaceSelector(
    (root) => beside !== null && selectSession(root, beside) !== undefined,
  )
  const held = useWorkspaceSelector((root) => holdsChat(root.workspace, beside))
  const artifact = useArtifactKey({
    gatewayId,
    artifactId,
    sessionId: listed && beside !== null ? beside : tab.sessionId,
  })
  useMarkOpened(artifact)
  const [width] = artifactPageWidth.usePreference()
  const onChoices = useCallback(
    (choices: Partial<ArtifactChoices>) =>
      void dispatch(issuesActions.artifactRead({ project: space, tab: tab.id, choices })),
    [dispatch, space, tab.id],
  )
  const onNewest = useCallback(
    (newest: FilePart) =>
      void dispatch(
        issuesActions.artifactSeen({ project: space, tab: tab.id, file: newest }),
      ),
    [dispatch, space, tab.id],
  )
  const onGone = useCallback(
    () => void dispatch(issuesActions.artifactGone({ project: space, tab: tab.id })),
    [dispatch, space, tab.id],
  )
  return (
    <div className="artifact-tab" data-artifact-tab={artifactId}>
      <ArtifactDocument
        artifact={artifact}
        chat={held && beside !== null ? beside : undefined}
        file={file}
        choices={tab.choices}
        onChoices={onChoices}
      >
        {({ title, kind, actions, body, leading, note, newest, gone, onEscape }) => (
          <section
            className="artifact-view artifact-tab-page"
            aria-label={title}
            data-artifact-view={artifactId}
            data-artifact-mode={tab.choices.mode}
            data-artifact-width={kind === "document" ? width : undefined}
          >
            <Newest file={newest} gone={gone} onNewest={onNewest} onGone={onGone} />
            <EscapeHandler onEscape={onEscape} />
            <div className="artifact-tab-bar">
              {leading}
              {note}
              <span className="artifact-toolbar-spacer" />
              {actions}
            </div>
            <div data-slot="focus-view-body" className="artifact-tab-body">
              {body}
            </div>
          </section>
        )}
      </ArtifactDocument>
      {tab.chat.shown ? <BesideChat space={space} tab={tab} panes={panes} /> : null}
    </div>
  )
}

function EscapeHandler({ onEscape }: { onEscape: (event: KeyboardEvent) => void }) {
  useEffect(() => {
    const handle = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented && !event.isComposing)
        onEscape(event)
    }
    window.addEventListener("keydown", handle)
    return () => window.removeEventListener("keydown", handle)
  }, [onEscape])
  return null
}

function Newest({
  file,
  gone,
  onNewest,
  onGone,
}: {
  file: FilePart | undefined
  gone: boolean
  onNewest: (file: FilePart) => void
  onGone: () => void
}) {
  useEffect(() => {
    if (file) onNewest(file)
  }, [file, onNewest])
  useEffect(() => {
    if (gone) onGone()
  }, [gone, onGone])
  return null
}

function BesideChat({
  space,
  tab,
  panes,
}: {
  space: string
  tab: ArtifactTab
  panes: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const chat = useWorkspaceSelector((root) =>
    tab.chat.sessionId === null ? undefined : selectSession(root, tab.chat.sessionId),
  )
  const fresh = hasNewChat(tab)
  return (
    <aside className="artifact-tab-chat" aria-label="Chat">
      <header className="artifact-tab-chat-head">
        {fresh ? (
          <strong>{chat?.title.trim() || "New chat"}</strong>
        ) : (
          <span>
            From <strong>{chat?.title.trim() || "Chat"}</strong>
          </span>
        )}
        <IconButton
          icon="close"
          label="Close chat"
          onClick={() => {
            dispatch(hideArtifactChat(space, tab.id))
            document.querySelector<HTMLElement>(".artifact-chat-bubble")?.focus()
          }}
        />
      </header>
      {fresh && !chat ? (
        <p className="artifact-tab-chat-about">
          <ArtifactGlyph kind={artifactKindOf(tab.file)} />
          <span>
            {artifactTitleOf(tab.file)}
            <small>Its first chat was deleted. This one can edit it too.</small>
          </span>
        </p>
      ) : null}
      <div className="project-chat artifact-tab-chat-panes">{panes}</div>
    </aside>
  )
}
