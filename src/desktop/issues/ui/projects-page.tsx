import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useContext, useMemo } from "react"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { ProjectFolder } from "../../ui/folder/project-folder"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useSidebarView } from "../../workspace"
import { openChannelCreation, showContent } from "../../workspace/adapters/store/commands"
import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import { useAsideApps, useOwnProjects } from "./own-projects"
import { showProject } from "../adapters/store/project-tabs-commands"
import { usePinnedProjects } from "./pinned-projects"
import { ProjectContextMenu } from "./project-menu"
import "./projects-page.css"

export function ProjectsPage() {
  const channels = useOwnProjects()
  const apps = useAsideApps()
  const { setMounted } = useContext(InstalledAppsContext)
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
            aria-label="New project"
            onClick={() => dispatch(openChannelCreation(undefined))}
          >
            <DesktopIcon name="add" />
            New
          </Button>
        </div>
        {channels.length + apps.length === 0 ? (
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
            {apps.map(({ appId, project, name, mayPin }) => (
              <ProjectCard
                key={project}
                id={project}
                name={name}
                pinned={false}
                onPin={mayPin ? () => void setMounted(appId, true) : undefined}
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
  onPin?: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const open = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
    dispatch(showProject(id))
  }
  return (
    <ProjectContextMenu id={id} pinned={pinned} onOpen={open} onPin={onPin}>
      <li className="projects-card" data-pinned={pinned || undefined}>
        <button type="button" className="projects-card-open" onClick={open}>
          <span className="projects-folder" aria-hidden="true">
            <ProjectFolder id={id} name={name} />
          </span>
          <span className="projects-card-name">{name}</span>
        </button>
      </li>
    </ProjectContextMenu>
  )
}
