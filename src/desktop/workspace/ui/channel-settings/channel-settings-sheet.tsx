import { useContext, useId, useRef, useState } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { useFeature } from "../../../app-mode"
import { IssueSourceSetting } from "../../../issues/ui/issue-source"
import { openSettings, useOffersTeams } from "../../../settings"
import { ReplyStyleControl } from "../../../settings/ui/reply-style-control"
import { Group, SettingsGroupSurface } from "../../../settings/ui/settings-controls"
import { WorktreesOfContext } from "../../../settings/ui/environments-provider"
import { useReplyStyleGateway } from "../../../settings/ui/settings-wiring"
import { ProjectToolsPage } from "../../../tools/ui/project-tools-page"
import { AppFace, projectFace } from "../../../ui/app-face/app-face"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { gatewayChannelId } from "../../adapters/gateway/gateway-views"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { teamProject } from "../../adapters/store/profile-commands"
import { selectChannel } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { useToolsOfProject } from "../use-tools-here"
import { ProjectAccessPage } from "./project-access-page"
import { LinkedFoldersSetting } from "./linked-folders"
import { ProjectWorktreesPage, useWorktreeComputers } from "./project-worktrees-page"
import { ChannelModelControl } from "./project-model"
import { OwnBranchesControl } from "./thread-branches"
import { useStepAgents } from "./use-step-agents"
import { WhereItRuns } from "./where-it-runs"
import { WhoDoesWhatPage } from "./who-does-what-page"
import "../../../settings/ui/settings.css"
import "../../../ui/choice-menu.css"
import "./channel-settings.css"

export type ChannelSettingsPage =
  "general" | "talk" | "steps" | "tools" | "worktrees" | "access"

const pageLooks: Record<
  ChannelSettingsPage,
  { readonly name: string; readonly icon: DesktopIconRole }
> = {
  general: { name: "General", icon: "preferences" },
  talk: { name: "How agents talk", icon: "chatSettings" },
  steps: { name: "Who does what", icon: "steps" },
  tools: { name: "Tools", icon: "tools" },
  worktrees: { name: "Worktrees", icon: "branch" },
  access: { name: "Access", icon: "teams" },
}

export default function ChannelSettingsSheet({
  channelId,
  name,
  initialPage,
  home,
  onClose,
  onClosed,
}: {
  channelId: string
  name: string
  initialPage?: ChannelSettingsPage
  home: HTMLElement | null
  onClose: () => void
  onClosed: () => void
}) {
  const replyStyle = useReplyStyleGateway()
  const tools = useToolsOfProject(channelId)
  const scope = gatewayChannelId(channelId)
  const teams = useOffersTeams()
  const followsProfiles = useWorkspaceSelector((state) =>
    teamProject(state.workspace, channelId),
  )
  const steps = useFeature("step-agents") && !followsProfiles
  const gatewayId = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.gatewayId ?? LOCAL_GATEWAY_ID,
  )
  const worktreesOf = useContext(WorktreesOfContext)
  const computers = useWorktreeComputers(channelId)
  const showsWorktrees = useFeature("own-worktree") && computers.length > 0
  const worktrees = showsWorktrees ? worktreesOf : undefined
  const owned = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.owner !== undefined,
  )
  const foldersLink = useWorkspaceSelector(
    (state) => state.workspace.foldersLink && gatewayId === LOCAL_GATEWAY_ID,
  )
  const pages: ChannelSettingsPage[] = [
    "general",
    ...(replyStyle ? (["talk"] as const) : []),
    ...(steps ? (["steps"] as const) : []),
    ...(tools ? (["tools"] as const) : []),
    ...(worktrees ? (["worktrees"] as const) : []),
    ...(teams && owned ? (["access"] as const) : []),
  ]
  const [chosen, setPage] = useState<ChannelSettingsPage>(initialPage ?? "general")
  const page = pages.includes(chosen) ? chosen : "general"
  const [visited, setVisited] = useState(page === "steps")
  if (page === "steps" && !visited) setVisited(true)
  const stepAgents = useStepAgents(channelId, visited)
  const tabs = useRef<(HTMLButtonElement | null)[]>([])
  const panelId = useId()
  const walk = (event: React.KeyboardEvent, at: number) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0
    if (step === 0) return
    event.preventDefault()
    const next = (at + step + pages.length) % pages.length
    setPage(pages[next] as ChannelSettingsPage)
    tabs.current[next]?.focus()
  }
  return (
    <Dialog
      open
      container={home}
      size="full"
      className="channel-settings settings-surface"
      data-channel-settings=""
      data-channel-settings-page={page}
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      onCloseAutoFocus={(event) => {
        event.preventDefault()
        onClosed()
      }}
      overlayClassName="channel-settings-overlay"
      title={
        <span className="channel-settings-name">
          <AppFace face={projectFace(channelId, name)} size={30} />
          <span>{name}</span>
        </span>
      }
      description={<span className="channel-settings-about">Project settings</span>}
      aside={
        <div role="tablist" aria-orientation="vertical" className="channel-settings-tabs">
          {pages.map((each, at) => (
            <button
              key={each}
              ref={(node) => {
                tabs.current[at] = node
              }}
              type="button"
              role="tab"
              className="channel-settings-tab"
              aria-selected={each === page}
              aria-controls={panelId}
              tabIndex={each === page ? 0 : -1}
              data-channel-settings-tab={each}
              onClick={() => setPage(each)}
              onKeyDown={(event) => walk(event, at)}
            >
              <DesktopIcon name={pageLooks[each].icon} size={16} />
              {pageLooks[each].name}
            </button>
          ))}
        </div>
      }
    >
      <div
        key={page}
        id={panelId}
        role="tabpanel"
        aria-label={pageLooks[page].name}
        className="channel-settings-page"
      >
        <h3 className="channel-settings-title">{pageLooks[page].name}</h3>
        <SettingsGroupSurface.Provider value="card">
          {page === "general" ? (
            <>
              <Group>
                {followsProfiles ? null : <ChannelModelControl channelId={channelId} />}
                <IssueSourceSetting channelId={channelId} />
                <OwnBranchesControl channelId={channelId} />
              </Group>
              <SettingsGroupSurface.Provider value="flat">
                <Group title="Where it runs">
                  <WhereItRuns channelId={channelId} />
                </Group>
              </SettingsGroupSurface.Provider>
              {foldersLink ? <LinkedFoldersSetting channelId={channelId} /> : null}
            </>
          ) : page === "steps" ? (
            <WhoDoesWhatPage channelId={channelId} steps={stepAgents} />
          ) : page === "tools" && tools ? (
            <ProjectToolsPage
              at={tools}
              onSettings={() => {
                onClose()
                openSettings("tools")
              }}
            />
          ) : page === "worktrees" && worktrees ? (
            <ProjectWorktreesPage
              channelId={channelId}
              computers={computers}
              worktreesOf={worktrees}
              onLeave={onClose}
            />
          ) : page === "access" ? (
            <ProjectAccessPage channelId={channelId} />
          ) : replyStyle ? (
            <div data-channel-settings-reply-style="">
              <Group>
                <ReplyStyleControl channelId={scope} gateway={replyStyle} />
              </Group>
            </div>
          ) : null}
        </SettingsGroupSurface.Provider>
      </div>
    </Dialog>
  )
}
