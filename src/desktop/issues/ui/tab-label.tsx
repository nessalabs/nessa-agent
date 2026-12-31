import type { ReactNode } from "react"
import type { IssueCard } from "@nessa/client/internal"
import { browserFavicons } from "../../browser/favicon-cache"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { shownStatus } from "../model/issue-copy"
import type { ProjectTab } from "../model/project-tabs"
import { selectProjectCopy } from "../adapters/store/issues-store"
import { PlaceGlyph, StatusRing } from "./issue-glyphs"
import { appName } from "../../installed-apps/model/app-name"
import { AppFace, GlyphTile } from "../../ui/app-face/app-face"
import { agentOf } from "../../workspace/model/workspace-index"
import { terminalAgentOf } from "../../workspace/model/terminal"
import { artifactKindOf, artifactTitleOf } from "../../workspace/model/artifacts"
import { ArtifactGlyph } from "../../workspace/ui/artifacts/artifact-glyph"
import { pageNames } from "../../workspace/model/sidebar-view"
import { useIssuesSelector } from "./issues-selector"
import { hostOf } from "./tab-ids"

const tiled = (glyph: ReactNode) => <GlyphTile>{glyph}</GlyphTile>

export function placeTabLabel(kind: "tasks" | "chats" | "artifacts"): {
  text: string
  icon: ReactNode
} {
  if (kind === "artifacts")
    return { text: "Artifacts", icon: tiled(<DesktopIcon name="library" />) }
  return kind === "tasks"
    ? { text: "Tasks", icon: tiled(<PlaceGlyph name="issues" />) }
    : { text: "Chats", icon: tiled(<DesktopIcon name="search" />) }
}

export function useTabLabel(
  project: string,
  tab: ProjectTab,
  favicon: string | null | undefined,
): { text: string; icon: ReactNode } {
  const copy = useIssuesSelector((root) => selectProjectCopy(root, project))
  const session = useWorkspaceSelector((root) =>
    tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, tab.sessionId)
      ? root.workspace.sessions[tab.sessionId]
      : undefined,
  )
  const terminal = useWorkspaceSelector((root) =>
    tab.kind === "terminal" && Object.hasOwn(root.workspace.terminals, tab.terminalId)
      ? root.workspace.terminals[tab.terminalId]
      : undefined,
  )
  if (tab.kind === "tasks" || tab.kind === "chats" || tab.kind === "artifacts")
    return placeTabLabel(tab.kind)
  if (tab.kind === "new")
    return { text: "New tab", icon: <AppFace face={{ kind: "newTab" }} size={16} /> }
  if (tab.kind === "handoffs")
    return { text: pageNames.handoffs, icon: tiled(<DesktopIcon name="handOff" />) }
  if (tab.kind === "workflows")
    return { text: "Workflows", icon: tiled(<DesktopIcon name="steps" />) }
  if (tab.kind === "history")
    return { text: "History", icon: tiled(<DesktopIcon name="history" />) }
  if (tab.kind === "bookmarks")
    return { text: "Bookmarks", icon: tiled(<DesktopIcon name="bookmark" />) }
  if (tab.kind === "task") {
    const card: IssueCard | undefined = Object.hasOwn(copy.held, tab.issueId)
      ? copy.held[tab.issueId]
      : undefined
    return {
      text: card ? card.title : "Task",
      icon: <StatusRing status={card ? shownStatus(copy, card) : "todo"} />,
    }
  }
  if (tab.kind === "chat") {
    const text = session?.title.trim() ? session.title : "New chat"
    return {
      text,
      icon: (
        <AppFace
          face={
            session ? { kind: "agent", agent: agentOf(session.model) } : { kind: "draft" }
          }
          size={16}
        />
      ),
    }
  }
  if (tab.kind === "terminal") {
    const text = withoutPath(terminal?.title ?? "") || "Terminal"
    const agent = terminalAgentOf(terminal)
    return {
      text,
      icon: (
        <AppFace
          face={agent ? { kind: "agent", agent } : { kind: "terminal" }}
          size={16}
        />
      ),
    }
  }
  if (tab.kind === "view")
    return {
      text: tab.title,
      icon: (
        <AppFace
          face={{ kind: "app", appId: tab.appId, name: appName(tab.appId) }}
          size={16}
        />
      ),
    }
  if (tab.kind === "artifact")
    return {
      text: artifactTitleOf(tab.file),
      icon: <ArtifactGlyph kind={artifactKindOf(tab.file)} />,
    }
  const icon =
    favicon !== undefined
      ? favicon
      : URL.canParse(tab.url)
        ? browserFavicons.peek(tab.url)
        : null
  return {
    text: tab.title ?? (tab.url ? (hostOf(tab.url) ?? tab.url) : "Browser"),
    icon: icon ? (
      <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
    ) : (
      tiled(<DesktopIcon name="site" />)
    ),
  }
}

export function withoutPath(title: string): string {
  return title
    .split(/\s+/)
    .filter((word) => !/^(~|\/|\.{1,2}\/)/.test(word) && !word.includes("/"))
    .join(" ")
    .trim()
}
