import { useVaultUnlock } from "../../../vault"
import type { CloudRefusal } from "../../cloud/model/refusal"

export function TryAgain({
  refusal,
  onAgain,
  className = "publish-text",
}: {
  refusal: CloudRefusal
  onAgain: () => void
  className?: string
}) {
  const ensure = useVaultUnlock()
  const isLocked = refusal.kind === "locked"
  const unlock = () =>
    void ensure().then((opened) => {
      if (opened) onAgain()
    })
  return (
    <button type="button" className={className} onClick={isLocked ? unlock : onAgain}>
      {isLocked ? "Unlock" : "Try again"}
    </button>
  )
}
