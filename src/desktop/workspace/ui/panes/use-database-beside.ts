import { useMemo } from "react"
import { turnOf } from "../../../ui/use-chat-look"
import { useHasDatabase } from "../../../databases/ui/databases-context"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import { databaseView, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolWay } from "../use-tools-here"

export function useDatabaseBeside(sessionId: string): Companion | undefined {
  const way = useToolWay(sessionId, "database")
  const isHere = useOwnFolderHere(sessionId)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const has = useHasDatabase(way === "helps" && isHere ? sessionId : undefined, turn)
  const shows = has || (way === "always" && isHere)
  return useMemo(
    () => (shows ? { appId: null, view: databaseView, title: "Database" } : undefined),
    [shows],
  )
}
