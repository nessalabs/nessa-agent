import {
  closeView,
  setViewSideChat,
  setViewSidebarHidden,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatView, selectSession } from "../../adapters/store/selectors"
import { companionKey } from "../../model/companion"
import { Conversation } from "../panes/conversation"
import { Suspense, useCallback, useState, type ComponentProps } from "react"
import type { ChangesView } from "./changes-view"
import type { ChatDecisions } from "./chat-decisions"
import type { ChatOutputs } from "./chat-outputs"
import type { ArtifactFocus } from "../artifacts/artifact-focus"
import type { ChatCompanion } from "./chat-companion"
import type { ChatImage } from "./chat-image"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import type { ViewFrame } from "./view-frame"
import "./chat-views.css"

const ignoreHeading = () => {}

export const chatDecisionsView = lazySurface<ComponentProps<typeof ChatDecisions>>(
  "Decisions",
  () => import("./chat-decisions").then((module) => ({ default: module.ChatDecisions })),
)
export const chatOutputsView = lazySurface<ComponentProps<typeof ChatOutputs>>(
  "Outputs",
  () => import("./chat-outputs").then((module) => ({ default: module.ChatOutputs })),
)
export const changesView = lazySurface<ComponentProps<typeof ChangesView>>(
  "Changes",
  () => import("./changes-view").then((module) => ({ default: module.ChangesView })),
)

export const artifactView = lazySurface<ComponentProps<typeof ArtifactFocus>>(
  "Artifact",
  () =>
    import("../artifacts/artifact-focus").then((module) => ({
      default: module.ArtifactFocus,
    })),
)

export const chatImageView = lazySurface<ComponentProps<typeof ChatImage>>("Image", () =>
  import("./chat-image").then((module) => ({ default: module.ChatImage })),
)

export const chatCompanionView = lazySurface<ComponentProps<typeof ChatCompanion>>(
  "Companion",
  () => import("./chat-companion").then((module) => ({ default: module.ChatCompanion })),
)

export function ChatViews() {
  const view = useWorkspaceSelector(selectChatView)
  const chat = useWorkspaceSelector((state) =>
    view ? selectSession(state, view.sessionId) : undefined,
  )
  const dispatch = useWorkspaceDispatch()
  const [home, setHome] = useState<HTMLElement | null>(null)
  const marker = useCallback((element: HTMLSpanElement | null) => {
    setHome(element?.closest<HTMLElement>("[data-surface]") ?? null)
  }, [])
  if (!view) return <span ref={marker} hidden />
  const frame: ViewFrame = {
    container: home,
    onClose: () => dispatch(closeView()),
    sidebarHidden: view.sidebarHidden,
    onSidebarHiddenChange: (hidden) => dispatch(setViewSidebarHidden({ hidden })),
    sideChat: chat && {
      label: chat.title ?? "Chat",
      shown: view.sideChat,
      onShownChange: (shown) => dispatch(setViewSideChat({ shown })),
      content: view.sideChat ? (
        <div className="chat-views-side-chat" data-chat-views-side={view.sessionId}>
          <Conversation
            key={view.sessionId}
            sessionId={view.sessionId}
            onHeadingVisible={ignoreHeading}
          />
        </div>
      ) : null,
    },
  }
  return (
    <>
      <span ref={marker} hidden />
      <SurfaceBoundary place="overlay" onClose={frame.onClose}>
        <Suspense fallback={null}>
          {view.kind === "decisions" ? (
            <chatDecisionsView.Surface
              sessionId={view.sessionId}
              askId={view.askId}
              frame={frame}
            />
          ) : view.kind === "outputs" ? (
            <chatOutputsView.Surface
              sessionId={view.sessionId}
              tabs={view.tabs}
              choices={view.artifact}
              frame={frame}
            />
          ) : view.kind === "artifact" ? (
            <artifactView.Surface key={view.artifactId} view={view} frame={frame} />
          ) : view.kind === "companion" ? (
            <chatCompanionView.Surface
              key={`${view.sessionId} ${companionKey(view.companion)}`}
              sessionId={view.sessionId}
              companion={view.companion}
              frame={frame}
            />
          ) : view.kind === "image" ? (
            <chatImageView.Surface
              key={view.image.kind === "held" ? view.image.image.digest : view.image.url}
              sessionId={view.sessionId}
              image={view.image}
              frame={frame}
            />
          ) : (
            <changesView.Surface view={view} frame={frame} />
          )}
        </Suspense>
      </SurfaceBoundary>
    </>
  )
}
