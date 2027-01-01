import { useEffect, useState } from "react"
import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import { Switch } from "@nessa-ui/react/switch"
import type { ProjectTool } from "@nessa/client/internal"
import { stackWhenCrowded, type AgentView, type ToolsAsk } from "../../../conversation"
import { DesktopIcon } from "../../ui/icons"
import type { ToolsAt } from "../application/tool-choices"
import { toolIds, toolLooks, toolNames } from "../model/tools"
import { toolIcons } from "./tool-icons"
import { useToolsAt } from "./tools-context"
import "./tools-ask-card.css"

const title = "Tools for this project"

export interface ToolsAskCardProps {
  readonly view: AgentView & { tools: ToolsAsk }
  readonly at: ToolsAt | undefined
  readonly disabled: boolean
  readonly onAdding: () => (first: ProjectTool) => void
}

export function ToolsAskCard({ view, at, disabled, onAdding }: ToolsAskCardProps) {
  const { viewId, tools: ask } = view
  useEffect(() => {
    at?.read().catch(() => undefined)
  }, [at, viewId])
  const suggestion = useToolsAt(at)?.suggestion
  const record = suggestion?.viewId === viewId ? suggestion : undefined
  const [left, setLeft] = useState<readonly ProjectTool[]>([])
  const [answering, setAnswering] = useState<"add" | "not_now">()
  const [isUnkept, setIsUnkept] = useState(false)
  const tile = (
    <MiniViewTile className="agent-view-tile">
      <DesktopIcon name="tools" size={15} />
    </MiniViewTile>
  )
  if (!at || record?.state !== "open")
    return (
      <MiniViewNote
        data-view={viewId}
        data-view-state={record?.state ?? "unknown"}
        className="agent-view-card"
        leading={tile}
        title={<span className="agent-view-title">{title}</span>}
        detail={
          record?.state === "added"
            ? `${toolNames(record.tools)} added`
            : record?.state === "not_now"
              ? "Not now"
              : ask.why
        }
      />
    )
  const offered = toolIds.filter((id) => record.tools.includes(id))
  const picked = offered.filter((id) => !left.includes(id))
  const isBusy = disabled || answering !== undefined
  const answer = async (tools: readonly ProjectTool[]) => {
    if (isBusy) return
    const onAdded = onAdding()
    setAnswering(tools.length > 0 ? "add" : "not_now")
    setIsUnkept(false)
    try {
      await at.answer({ viewId, tools })
      const [first] = tools
      if (first) onAdded(first)
    } catch {
      setIsUnkept(true)
      await at.read().catch(() => undefined)
    } finally {
      setAnswering(undefined)
    }
  }
  return (
    <MiniView
      label={title}
      data-view={viewId}
      data-view-state="open"
      className="agent-view-card agent-view"
    >
      <header className="agent-view-to">
        {tile}
        <span className="agent-view-name nessa-text-4">
          <span>{title}</span>
          <span className="agent-view-subject">{ask.why}</span>
        </span>
      </header>
      <ul className="tools-ask-list">
        {offered.map((id) => (
          <li key={id} data-tool={id}>
            <DesktopIcon name={toolIcons[id]} size={16} />
            <span className="nessa-text-4">{toolLooks[id].name}</span>
            <Switch
              aria-label={toolLooks[id].name}
              checked={picked.includes(id)}
              disabled={isBusy}
              onCheckedChange={(isOn) =>
                setLeft((now) =>
                  isOn ? now.filter((each) => each !== id) : [...now, id],
                )
              }
            />
          </li>
        ))}
      </ul>
      {isUnkept ? (
        <p role="alert" className="agent-view-problem nessa-text-3">
          Couldn’t save that. Try again in a moment.
        </p>
      ) : null}
      <footer ref={stackWhenCrowded} className="agent-view-actions">
        <MiniViewAction
          size="small"
          type="button"
          emphasis="quiet"
          disabled={isBusy}
          aria-busy={answering === "not_now"}
          onClick={() => void answer([])}
        >
          Not now
        </MiniViewAction>
        <MiniViewAction
          size="small"
          type="button"
          emphasis="main"
          disabled={isBusy || picked.length === 0}
          aria-busy={answering === "add"}
          onClick={() => void answer(picked)}
        >
          {picked.length === 0 ? "Add" : `Add ${picked.length}`}
        </MiniViewAction>
      </footer>
    </MiniView>
  )
}
