import { AppWindow } from "lucide-react"
import type { ReactNode } from "react"
import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import {
  pressedLabel,
  type AgentView,
  type AgentViewAction,
  type PageAsk,
  type PageFile,
} from "../model/agent-view"
import { useKeepPage } from "./use-kept-pages"
import { MADE_BY, useLivePage } from "./use-live-page"
import { ViewActions } from "./view-actions"
import "./page-card.css"

type PageCardProps = {
  view: AgentView
  page: PageAsk
  file: PageFile
  sessionId: string | undefined
  opensPage: boolean
  pressing: string | undefined
  disabled: boolean
  onPress: (action: AgentViewAction, turnId: string) => void
}

const tile = (
  <MiniViewTile className="agent-view-tile">
    <AppWindow />
  </MiniViewTile>
)

export function PageCard(props: PageCardProps) {
  const { view, page, file } = props
  if (view.state === "open") return <OpenPageCard key={file.digest} {...props} />
  const chosen = pressedLabel(view)
  return (
    <PageNote
      view={view}
      title={page.title}
      detail={chosen === undefined ? MADE_BY : `You chose ${chosen}`}
    />
  )
}

function PageNote({
  view,
  title,
  why,
  detail,
  action,
}: {
  view: AgentView
  title: string
  why?: string
  detail: ReactNode
  action?: ReactNode
}) {
  return (
    <MiniViewNote
      data-view={view.viewId}
      data-view-state={view.state}
      data-page={why}
      className="agent-view-card page-card-note"
      leading={tile}
      title={
        <span className="agent-view-title" title={title}>
          {title}
        </span>
      }
      detail={detail}
      action={action}
    />
  )
}

function OpenPageCard({
  view,
  page,
  file,
  sessionId,
  opensPage,
  pressing,
  disabled,
  onPress,
}: PageCardProps) {
  const at = useLivePage({
    place: view.viewId,
    artifactId: page.artifactId,
    file,
    sessionId,
    opens: opensPage ? "offered" : "asked",
  })
  if (at.rests) {
    const { why, says, button, open } = at.rests
    return (
      <PageNote
        view={view}
        title={page.title}
        why={why}
        detail={why === "closed" ? says : <span role="status">{says}</span>}
        action={
          open ? (
            <MiniViewAction size="small" onClick={open}>
              {button}
            </MiniViewAction>
          ) : null
        }
      />
    )
  }
  return (
    <MiniView
      ref={at.box}
      tabIndex={-1}
      label={page.title}
      data-view={view.viewId}
      data-view-state={view.state}
      data-page={at.kind}
      className="agent-view-card agent-view page-card"
    >
      <PageHeader page={page} file={file} />
      <div className="page-card-frame" data-height={page.height}>
        {at.stage(page.title)}
      </div>
      <ViewActions
        actions={view.actions}
        pressing={pressing}
        disabled={disabled}
        onChoose={(action) => onPress(action, crypto.randomUUID())}
      />
    </MiniView>
  )
}

function PageHeader({ page, file }: { page: PageAsk; file: PageFile }) {
  const keep = useKeepPage({
    artifactId: page.artifactId,
    version: file.version,
    title: page.title,
  })
  return (
    <header className="agent-view-to">
      {tile}
      <span className="agent-view-name nessa-text-4">
        <span>{page.title}</span>
        {keep?.says ? (
          <span key="says" role="alert" className="agent-view-subject">
            {keep.says}
          </span>
        ) : (
          <span key="made" className="agent-view-subject">
            {MADE_BY}
          </span>
        )}
      </span>
      {keep ? (
        <MiniViewAction
          size="small"
          className="page-card-keep"
          aria-disabled={keep.isKept || undefined}
          onClick={keep.press}
        >
          {keep.isKept ? "Kept" : "Keep"}
        </MiniViewAction>
      ) : null}
    </header>
  )
}
