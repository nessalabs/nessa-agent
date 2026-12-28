import { useCallback, useEffect, useRef, useState } from "react"
import { removeCompanion, type ChangeOutcome } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import type { CompanionRef } from "../../model/companion"
import { useReturnFocus } from "./return-focus"

export function useRemoveCompanion({
  sessionId,
  companion,
  onClose,
  inTurn = (write) => write(),
}: {
  sessionId: string
  companion: CompanionRef
  onClose: () => void
  inTurn?: (write: () => Promise<ChangeOutcome>) => Promise<ChangeOutcome>
}) {
  const dispatch = useWorkspaceDispatch()
  const [refused, setRefused] = useState(false)
  const open = useRef(true)
  useEffect(() => {
    open.current = true
    return () => {
      open.current = false
    }
  }, [])
  const removed = useRef(false)
  const onCloseAutoFocus = useReturnFocus(useCallback(() => removed.current, []))
  const remove = () => {
    setRefused(false)
    void inTurn(() => dispatch(removeCompanion({ sessionId, companion }))).then(
      (outcome) => {
        if (!open.current) return
        if (outcome !== "sent") return setRefused(true)
        removed.current = true
        onClose()
      },
    )
  }
  return { refused, remove, onCloseAutoFocus }
}
