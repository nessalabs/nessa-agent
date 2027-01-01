import { useEffect, useState } from "react"
import { Choice, Group, ItemRow } from "../../settings/ui/settings-controls"
import { ReadFailure } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import type { ToolsAt } from "../application/tool-choices"
import { toolIds, toolLooks, toolWays } from "../model/tools"
import { toolIcons } from "./tool-icons"
import { useToolPicks } from "./use-tool-picks"

const SAME = "same"
const options = [{ id: SAME, label: "Same as Settings" }, ...toolWays] as const

export function ProjectToolsPage({
  at,
  onSettings,
}: {
  at: ToolsAt
  onSettings: () => void
}) {
  const { tools, wayOf, pick, isUnkept } = useToolPicks(at)
  const [isUnread, setIsUnread] = useState(false)
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let isHere = true
    at.read().then(
      () => isHere && setIsUnread(false),
      () => isHere && setIsUnread(true),
    )
    return () => {
      isHere = false
    }
  }, [at, tries])
  if (!tools)
    return isUnread ? (
      <ReadFailure
        text="Nessa couldn’t read which tools show here."
        retry={() => setTries((count) => count + 1)}
      />
    ) : null
  if (!tools.project)
    return (
      <p className="teams-empty" role="status">
        Only the person whose project this is can choose its tools.
      </p>
    )
  return (
    <div data-project-tools="">
      <Group
        note={
          <>
            Settings has the usual choice for every project.{" "}
            <button type="button" className="teams-text-button" onClick={onSettings}>
              Open Settings
            </button>
          </>
        }
      >
        {toolIds.map((id) => {
          const { name, detail } = toolLooks[id]
          return (
            <ItemRow
              key={id}
              label={name}
              detail={detail}
              leading={<DesktopIcon name={toolIcons[id]} size={16} />}
              data-tool={id}
              control={
                <Choice
                  label={name}
                  value={wayOf(id) ?? SAME}
                  options={options}
                  onChange={(way) => pick(id, way === SAME ? undefined : way)}
                />
              }
            />
          )
        })}
      </Group>
      {isUnkept ? (
        <p role="alert" className="channel-settings-failure">
          Couldn’t save that. Try again in a moment.
        </p>
      ) : null}
    </div>
  )
}
