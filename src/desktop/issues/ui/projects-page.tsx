import { LabFolder } from "../../icon-lab/lab-folder"
import { look as lab } from "../../icon-lab/icon-lab"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useMemo, type CSSProperties } from "react"
import { AppFace, projectFace } from "../../ui/app-face/app-face"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useSidebarView } from "../../workspace"
import { openChannelCreation, showContent } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { selectChannels } from "../../workspace/adapters/store/selectors"
import { showProject } from "../adapters/store/project-tabs-commands"
import { usePinnedProjects } from "./pinned-projects"
import { useProjectFace } from "./project-icons"
import { ProjectContextMenu } from "./project-menu"
import "./projects-page.css"

export function ProjectsPage() {
  const channels = useWorkspaceSelector(selectChannels)
  const dispatch = useWorkspaceDispatch()
  const ids = useMemo(() => channels.map((channel) => channel.id), [channels])
  const { pinnedNow, toggle } = usePinnedProjects(ids)
  return (
    <div className="projects-page">
      <div className="projects-page-in">
        <div className="projects-page-head">
          <h1 className="projects-page-title">Projects</h1>
          <Button
            variant="inverse"
            size="30"
            onClick={() => dispatch(openChannelCreation(undefined))}
          >
            <DesktopIcon name="add" />
            New project
          </Button>
        </div>
        {channels.length === 0 ? (
          <EmptyState className="projects-page-empty" title="No projects yet" />
        ) : (
          <ul className="projects-grid" aria-label="Projects">
            {channels.map((channel) => (
              <ProjectCard
                key={channel.id}
                id={channel.id}
                name={channel.name}
                pinned={pinnedNow(channel.id)}
                onPin={() => toggle(channel.id)}
              />
            ))}
          </ul>
        )}
      </div>
    </div>
  )
}

function ProjectCard({
  id,
  name,
  pinned,
  onPin,
}: {
  id: string
  name: string
  pinned: boolean
  onPin: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const { hue } = useProjectFace(id, name)
  const open = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
    dispatch(showProject(id))
  }
  return (
    <ProjectContextMenu id={id} pinned={pinned} onOpen={open} onPin={onPin}>
      <li
        className="projects-card"
        data-pinned={pinned || undefined}
        data-neutral={hue === null || undefined}
        style={{ "--folder-hue": hue ?? 0 } as CSSProperties}
      >
        <button type="button" className="projects-card-open" onClick={open}>
          {lab ? (
            <span className="projects-folder" aria-hidden="true">
              <LabFolder id={id} name={name} size={22} />
            </span>
          ) : (
            <span className="projects-folder" aria-hidden="true">
              <span className="projects-folder-back" />
              <span className="projects-folder-front">
                <AppFace face={projectFace(id, name)} look="bare" />
              </span>
            </span>
          )}
          <span className="projects-card-name">{name}</span>
        </button>
      </li>
    </ProjectContextMenu>
  )
}
