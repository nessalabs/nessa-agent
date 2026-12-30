import { useMemo } from "react"
import { useFeature } from "../../../app-mode"
import { useHasDatabase } from "../../../databases/ui/databases-context"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import { databaseView, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"

export function useDatabaseBeside(sessionId: string): Companion | undefined {
  const isOn = useFeature("database")
  const isHere = useOwnFolderHere(sessionId)
  const isWorking = useWorkspaceSelector(
    (state) => selectSession(state, sessionId)?.status === "running",
  )
  const has = useHasDatabase(isOn && isHere ? sessionId : undefined, isWorking)
  return useMemo(
    () => (has ? { appId: null, view: databaseView, title: "Database" } : undefined),
    [has],
  )
}
