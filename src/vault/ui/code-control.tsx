import { useState } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { Button } from "@nessa-ui/react/button"
import { usePortalContainer } from "@nessa-ui/react/lib/portal-container"
import type { VaultSource } from "../application/ports"
import { useVaultForeground, useVaultSource, useVaultStanding } from "./provider"
import {
  codeStepBusy,
  codeStepTitle,
  RecoveryCodeSteps,
  useRecoveryCode,
} from "./recovery-code"
import "./vault.css"

export function VaultRecoveryCodeControl() {
  const source = useVaultSource()
  return source ? <MountedCodeControl source={source} /> : null
}

const setOn = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
  year: "numeric",
})

function MountedCodeControl({ source }: { source: VaultSource }) {
  const container = usePortalContainer()
  const [shown, setShown] = useState(false)
  const { standing, reread } = useVaultStanding()
  const { open, end } = useVaultForeground(() => setShown(true))
  const close = () => {
    setShown(false)
    end()
    reread()
  }
  const { step, steps } = useRecoveryCode(source, shown, close)
  const setAt = standing?.recoveryCodeSetAt
  return (
    <>
      <span className="vault-code-row">
        {standing ? (
          <span className="vault-hint" data-recovery-code-set={setAt !== undefined}>
            {setAt === undefined ? "Not set" : `Set ${setOn.format(setAt)}`}
          </span>
        ) : null}
        <Button
          variant="tinted"
          size="28"
          onClick={() => {
            void open()
          }}
        >
          {setAt === undefined ? "Make a code" : "Make a new code"}
        </Button>
      </span>
      {shown ? (
        <Dialog
          open
          container={container}
          title={codeStepTitle(step)}
          onOpenChange={(next) => {
            if (!next && !codeStepBusy(step)) close()
          }}
        >
          <div className="vault-dialog" data-vault-code={step?.kind}>
            <RecoveryCodeSteps
              step={step}
              steps={steps}
              replaces={setAt !== undefined}
              onCancel={close}
            />
          </div>
        </Dialog>
      ) : null}
    </>
  )
}
