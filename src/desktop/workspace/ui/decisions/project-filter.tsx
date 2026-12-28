import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchableListbox } from "@nessa-ui/react/searchable-listbox"
import { DesktopIcon } from "../../../ui/icons"
import type { ProjectRow } from "../../model/decision-insights"

export function ProjectFilter({
  projects,
  value,
  onValue,
}: {
  projects: readonly ProjectRow[]
  value: string | null
  onValue: (projectId: string | null) => void
}) {
  const [open, setOpen] = useState(false)
  const holder = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const panelId = useId()
  const all = {
    projectId: "",
    name: "All projects",
    decided: undefined as number | undefined,
  }
  const items = [
    all,
    ...projects.map((each) => ({
      projectId: each.projectId,
      name: each.name,
      decided: each.totals.decided as number | undefined,
    })),
  ]
  const current =
    items.find((each) => each.projectId === (value ?? "")) ??
    (value ? { projectId: value, name: value, decided: undefined } : all)
  useEffect(() => {
    if (!open) return
    holder.current?.querySelector<HTMLInputElement>("input")?.focus()
  }, [open])
  const close = (refocus: boolean) => {
    setOpen(false)
    if (refocus) trigger.current?.focus()
  }
  return (
    <div
      ref={holder}
      className="decisions-overview-filter"
      data-decisions-project-filter={open ? "open" : ""}
      onBlur={(event) => {
        if (open && !holder.current?.contains(event.relatedTarget as Node | null))
          close(false)
      }}
      onKeyDown={(event: KeyboardEvent) => {
        if (event.key === "Escape" && open) {
          event.preventDefault()
          event.stopPropagation()
          close(true)
        }
      }}
    >
      <Button
        ref={trigger}
        variant="plain"
        size="28"
        className="decisions-overview-filter-button"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        data-decisions-project-button=""
        onClick={() => setOpen(!open)}
      >
        <span>{current.name}</span>
        <DesktopIcon name="chevronDown" />
      </Button>
      {open ? (
        <div
          id={panelId}
          role="dialog"
          aria-label="Choose a project"
          className="decisions-overview-filter-panel"
        >
          <SearchableListbox
            items={items}
            getItemId={(item) => item.projectId || "all"}
            getItemKeywords={(item) => [item.name]}
            value={current.projectId || "all"}
            listLabel="Projects"
            searchPlaceholder="Find a project"
            emptyMessage="No project matches"
            onValueChange={(_id, item) => {
              onValue(item.projectId || null)
              close(true)
            }}
            renderItem={(item) => (
              <span className="decisions-overview-filter-row">
                <span>{item.name}</span>
                {item.decided !== undefined ? (
                  <span className="decisions-overview-faint">{item.decided} decided</span>
                ) : null}
              </span>
            )}
          />
        </div>
      ) : null}
    </div>
  )
}
