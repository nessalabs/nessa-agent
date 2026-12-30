import { useMemo } from "react"
import { browserFavicons } from "../../browser/favicon-cache"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { leadOf } from "../adapters/store/project-tabs-root"
import { pageTabOf } from "../adapters/store/places-slice"
import { shownTab as shownTabOf } from "../adapters/store/issues-store"
import { AppFace, type FaceKind, faceKey, projectFace } from "../../ui/app-face/app-face"
import type { WorkspaceState } from "../../workspace/application/workspace-state"
import { agentOf } from "../../workspace/model/workspace-index"
import { type PaneLayout, panesOf } from "../../split-panes/model/pane-layout"
import { appName } from "../../installed-apps/model/app-name"
import { paneItemOf } from "../../workspace/model/pane-item"
import { terminalAgentOf } from "../../workspace/model/terminal"
import { placeOfProject, spaceOf } from "../model/space"
import { type WithIssues, useIssuesSelector } from "./issues-selector"

export function useTabLayout(
  project: string,
  id: string,
  holds: boolean,
): PaneLayout | null {
  return useWorkspaceSelector((root) => {
    if (!holds) return null
    const places = (root as unknown as WithIssues).issues.places
    const key = `${project}/${id}`
    if (shownTabOf(places)?.key === key) return root.workspace.panes
    const held = root.workspace.tabLayouts
    return Object.hasOwn(held, key) ? (held[key] ?? null) : null
  })
}

function appFace(appId: string): FaceKind {
  return { kind: "app", appId, name: appName(appId) }
}

function faceOf(
  root: WithIssues & { workspace: WorkspaceState },
  item: string,
): FaceKind {
  const parsed = paneItemOf(item)
  const workspace = root.workspace
  if (parsed?.kind === "terminal") {
    const terminal = Object.hasOwn(workspace.terminals, parsed.terminalId)
      ? workspace.terminals[parsed.terminalId]
      : undefined
    const agent = terminalAgentOf(terminal)
    return agent ? { kind: "agent", agent } : { kind: "terminal" }
  }
  if (parsed?.kind === "app") return appFace(parsed.app.appId)
  if (parsed?.kind === "page") {
    const url = pageTabOf(root.issues.places, parsed.pageId)?.url ?? ""
    return { kind: "site", icon: URL.canParse(url) ? browserFavicons.peek(url) : null }
  }
  if (parsed?.kind !== "session") return { kind: "draft" }
  const session = Object.hasOwn(workspace.sessions, parsed.sessionId)
    ? workspace.sessions[parsed.sessionId]
    : undefined
  if (!session) return { kind: "draft" }
  if (leadOf(workspace, session.channelId) === parsed.sessionId)
    return placeFaceOf(root, session.channelId)
  return { kind: "agent", agent: agentOf(session.model) }
}

function placeFaceOf(
  { workspace, issues }: WithIssues & { workspace: WorkspaceState },
  project: string,
): FaceKind {
  const place = spaceOf(placeOfProject(project, issues.places.appProjects))
  if (place.kind === "app") return appFace(place.appId ?? "")
  return projectFace(
    project,
    workspace.channels.find((each) => each.id === project)?.name ?? project,
  )
}

function usePaneFaces(items: readonly string[]): FaceKind[] {
  const joined = useIssuesSelector((root) =>
    items
      .map((item) =>
        JSON.stringify(faceOf(root as WithIssues & { workspace: WorkspaceState }, item)),
      )
      .join("\n"),
  )
  return useMemo(
    () =>
      joined === "" ? [] : joined.split("\n").map((each) => JSON.parse(each) as FaceKind),
    [joined],
  )
}

export function PaneStack({ layout }: { layout: PaneLayout }) {
  const all = panesOf(layout)
  const focused = all.find((pane) => pane.key === layout.focused) ?? all[0]
  const shown = [focused, ...all.filter((pane) => pane !== focused)].slice(0, 3)
  const faces = usePaneFaces(shown.map((pane) => pane.item))
  const seen = new Map<string, number>()
  const cards = faces.map((face, depth) => {
    const kind = faceKey(face)
    const nth = seen.get(kind) ?? 0
    seen.set(kind, nth + 1)
    return { key: `${kind}#${nth}`, face, depth }
  })
  const ordered = [...cards].sort((x, y) => (x.key < y.key ? -1 : x.key > y.key ? 1 : 0))
  return (
    <span className="project-tab-stack">
      {ordered.map((card) => (
        <span key={card.key} className="project-tab-stack-face" data-depth={card.depth}>
          <AppFace face={card.face} size={16} />
        </span>
      ))}
    </span>
  )
}

export function ProjectFace({
  project,
  size = 16,
  working = false,
}: {
  project: string
  size?: number
  working?: boolean
}) {
  const name = useWorkspaceSelector(
    (root) =>
      root.workspace.channels.find((each) => each.id === project)?.name ?? project,
  )
  const space = spaceOf(project)
  const face =
    space.kind === "app" ? appFace(space.appId ?? "") : projectFace(project, name)
  return <AppFace face={face} size={size} working={working} />
}

export function PaneFace({ item, size = 16 }: { item: string; size?: number }) {
  const [face] = usePaneFaces([item])
  return face ? <AppFace face={face} size={size} /> : null
}
