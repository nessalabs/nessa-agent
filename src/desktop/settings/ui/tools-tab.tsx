import { useContext } from "react"
import type { ProjectTool } from "@nessa/client/internal"
import { toolIds, toolWays } from "../../tools/model/tools"
import { toolIcons } from "../../tools/ui/tool-icons"
import { DesktopIcon } from "../../ui/icons"
import { setting } from "../model/settings-catalogue"
import { ConnectNote } from "./connect-note"
import { useToolValues } from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { Choice, FoundSetting, Group, ItemRow, Toggle } from "./settings-controls"
import { Section } from "./settings-section"

type Values = ReturnType<typeof useToolValues>

function ToolRow({ tool, values }: { tool: ProjectTool; values: Values }) {
  const id = `tool-${tool}` as const
  const row = setting(id)
  const field = values?.field(tool)
  const reading = field?.reading
  const status = field && readingStatus(field)
  return (
    <ItemRow
      label={row.label}
      detail={status ?? [row.detail, field?.note].filter(Boolean).join(" ")}
      leading={<DesktopIcon name={toolIcons[tool]} size={16} />}
      setting={id}
      found={useContext(FoundSetting) === id}
      unavailable={!field || status !== undefined}
      data-tool={tool}
      control={
        <Choice
          label={row.label}
          value={reading?.kind === "same" ? reading.value : undefined}
          options={toolWays}
          placeholder={reading?.kind === "different" ? "Mixed" : "–"}
          onChange={(way) => void values?.change({ [tool]: way })}
        />
      }
    />
  )
}

function SuggestRow({ values }: { values: Values }) {
  const row = setting("suggest-tools")
  const field = values?.field("suggestions")
  const reading = field?.reading
  const status = field && readingStatus(field)
  return (
    <ItemRow
      label={row.label}
      detail={status ?? [row.detail, field?.note].filter(Boolean).join(" ")}
      setting="suggest-tools"
      found={useContext(FoundSetting) === "suggest-tools"}
      unavailable={!field || status !== undefined}
      control={
        reading?.kind === "same" || reading?.kind === "different" ? (
          <Toggle
            menuLabel={row.label}
            checked={reading.kind === "same" ? reading.value : "mixed"}
            onChange={(suggestions) => void values?.change({ suggestions })}
          />
        ) : undefined
      }
    />
  )
}

export function ToolsTab() {
  const values = useToolValues()
  return (
    <>
      {values ? null : <ConnectNote />}
      <Section id="tools">
        <Group note="A tool loads when you open it. Agents aren’t told about tools that are off.">
          {toolIds.map((tool) => (
            <ToolRow key={tool} tool={tool} values={values} />
          ))}
        </Group>
        <Group>
          <SuggestRow values={values} />
          <EnvironmentUnread values={values} />
        </Group>
      </Section>
    </>
  )
}
