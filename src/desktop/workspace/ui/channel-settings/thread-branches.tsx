import { useState } from "react"
import { useFeature } from "../../../app-mode"
import { ItemRow, Toggle } from "../../../settings/ui/settings-controls"
import { setOwnBranches } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { channelFailure } from "../../application/ports"

const label = "New branch for each task"

export function OwnBranchesControl({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const isOffered = useFeature("own-worktree")
  const kept = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.ownBranches,
  )
  const [wanted, setWanted] = useState<boolean>()
  const [failure, setFailure] = useState<string>()
  if (!isOffered || kept === undefined) return null
  const change = async (on: boolean) => {
    setWanted(on)
    setFailure(undefined)
    try {
      await dispatch(setOwnBranches({ channelId, on }))
    } catch (error) {
      setFailure(
        channelFailure(error) === "not_allowed"
          ? "You can’t change this project."
          : "Couldn’t save that. Try again in a moment.",
      )
    } finally {
      setWanted(undefined)
    }
  }
  return (
    <div data-thread-branches={channelId}>
      <ItemRow
        label={label}
        detail="Agents work apart, then merge."
        control={
          <Toggle
            menuLabel={label}
            checked={wanted ?? kept}
            busy={wanted !== undefined}
            onChange={(on) => void change(on)}
          />
        }
      />
      {failure ? (
        <p role="alert" className="channel-settings-failure">
          {failure}
        </p>
      ) : null}
    </div>
  )
}
