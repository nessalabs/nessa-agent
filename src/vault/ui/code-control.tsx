import { useEffect, useRef, useState } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { Button } from "@nessa-ui/react/button"
import { usePortalContainer } from "@nessa-ui/react/lib/portal-container"
import type { VaultSource } from "../application/ports"
import {
  useVaultChangeOwnership,
  useVaultForeground,
  useVaultSource,
  useVaultStanding,
} from "./provider"
import {
  codeStepAbout,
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

const read = (source: VaultSource) => source.status().catch(() => undefined)

function MountedCodeControl({ source }: { source: VaultSource }) {
  const [shown, setShown] = useState(false)
  const [replaces, setReplaces] = useState(false)
  const standing = useVaultStanding()
  const { open, end } = useVaultForeground(
    () => setShown(true),
    async (ensure) => {
      const before = await read(source)
      if (!(await ensure())) return false
      const now = await read(source)
      const hasCode = now?.recoveryCodeSetAtMs !== undefined
      setReplaces(hasCode)
      return !(hasCode && before?.state === "unconfigured")
    },
  )
  const close = () => {
    setShown(false)
    end()
  }
  const setAt = standing?.recoveryCodeSetAtMs
  return (
    <>
      <span className="vault-code-row">
        {standing ? (
          <span className="settings-value" data-recovery-code-set={setAt !== undefined}>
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
        <CodeDialog
          source={source}
          replaces={replaces}
          onConfirmed={close}
          onCancel={close}
        />
      ) : null}
    </>
  )
}

export function VaultRecoveryCodeDialog(ends: {
  onConfirmed: () => void
  onCancel: () => void
}) {
  const source = useVaultSource()
  const { begin, end } = useVaultChangeOwnership()
  const [shown, setShown] = useState(false)
  const latest = useRef(ends)
  latest.current = ends
  useEffect(() => {
    if (source && begin()) setShown(true)
    else latest.current.onCancel()
    return end
  }, [source, begin, end])
  const close = (then: () => void) => () => {
    setShown(false)
    end()
    then()
  }
  return source && shown ? (
    <CodeDialog
      source={source}
      replaces={false}
      onConfirmed={close(ends.onConfirmed)}
      onCancel={close(ends.onCancel)}
    />
  ) : null
}

function CodeDialog({
  source,
  replaces,
  onConfirmed,
  onCancel,
}: {
  source: VaultSource
  replaces: boolean
  onConfirmed: () => void
  onCancel: () => void
}) {
  const container = usePortalContainer()
  const { step, steps } = useRecoveryCode(source, true, onConfirmed)
  return (
    <Dialog
      open
      container={container}
      title={codeStepTitle(step)}
      description={codeStepAbout(step, replaces)}
      onOpenChange={(next) => {
        if (!next && !codeStepBusy(step)) onCancel()
      }}
    >
      <div className="vault-dialog" data-vault-code={step?.kind}>
        <RecoveryCodeSteps
          step={step}
          steps={steps}
          hasCode={replaces}
          onCancel={onCancel}
        />
      </div>
    </Dialog>
  )
}
