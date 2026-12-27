import { useEffect, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useElapsed, useNow } from "../../../clock"
import { IconButton } from "../../ui/icon-button"
import type { Phone } from "../model/phones"
import { setupOf } from "../model/setup-steps"
import { LivePhone } from "./live-phone"
import { PhoneMenu } from "./phone-menu"
import { SetupSteps } from "./setup-steps"
import type { SimulatorsHere } from "./simulators-context"
import "./simulator-view.css"
import { useInputs } from "./use-inputs"
import { usePhone } from "./use-phone"
import { WaitingPhone } from "./waiting-phone"

const slowMs = 15_000

function useIsSlow(isStarting: boolean): boolean {
  const elapsed = useElapsed()
  const [since, setSince] = useState<number>()
  useEffect(() => {
    setSince(isStarting ? elapsed() : undefined)
  }, [isStarting, elapsed])
  useNow(5_000)
  return since !== undefined && elapsed() - since >= slowMs
}

function PhoneOn({
  here,
  phone,
  onEnded,
  onTrouble,
  onWorked,
}: {
  here: SimulatorsHere
  phone: Phone
  onEnded: () => void
  onTrouble: (words: string) => void
  onWorked: () => void
}) {
  const send = useInputs({
    source: here.source,
    phoneId: phone.phoneId,
    onTrouble,
    onWorked,
  })
  return (
    <>
      <LivePhone here={here} phone={phone} onInput={send} onEnded={onEnded} />
      <div className="phone-controls" role="toolbar" aria-label="Phone buttons">
        <IconButton
          icon="home"
          label="Home"
          size="lg"
          tooltipSide="above"
          onClick={() => send({ kind: "press", button: "home" })}
        />
        <IconButton
          icon="privateChannel"
          label="Lock or wake"
          size="lg"
          tooltipSide="above"
          onClick={() => send({ kind: "press", button: "side" })}
        />
      </div>
    </>
  )
}

export function SimulatorView({
  here,
  beside,
  onBeside,
  onTurnedOff,
  children,
}: {
  here: SimulatorsHere
  beside: string | undefined
  onBeside: (phone: Phone) => void
  onTurnedOff: (phoneId: string) => void
  children: (parts: { toolbar: ReactNode; page: ReactNode }) => ReactNode
}) {
  const phone = usePhone({ source: here.source, beside, onBeside, onTurnedOff })
  const { shown, trouble } = phone
  const isSlow = useIsSlow(shown.kind === "phone" && shown.power === "starting")
  const toolbar = (
    <>
      {shown.kind === "phone" && shown.phone ? (
        <PhoneMenu
          phone={shown.phone}
          phones={phone.phones}
          isOn={shown.power === "on"}
          onPick={phone.pick}
          onTurnOff={() => {
            if (shown.phone) void phone.stop(shown.phone.phoneId)
          }}
        />
      ) : (
        <span className="artifact-toolbar-title">Simulator</span>
      )}
      <span className="phone-trouble" role="status" title={trouble}>
        {trouble}
      </span>
    </>
  )
  const page = () => {
    switch (shown.kind) {
      case "looking":
        return <div className="phone-looking" role="status" aria-label="Looking" />
      case "refused":
        return (
          <EmptyState
            title={
              shown.why === "denied"
                ? "You can’t use simulators here"
                : "Can’t reach this Mac’s simulators"
            }
            description={
              shown.why === "denied"
                ? "The owner of this Nessa can use them."
                : "Nessa didn’t answer. It tries again by itself."
            }
            action={
              shown.why === "denied" ? undefined : (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void phone.look()}
                >
                  Try again
                </Button>
              )
            }
          />
        )
      case "setup":
        return (
          <SetupSteps
            setup={setupOf(shown.missing, shown.install, shown.freeMegabytes)}
            onDownload={() => void phone.download()}
            onCancel={() => void phone.cancelDownload()}
          />
        )
      case "phone":
        return shown.phone && shown.power === "on" ? (
          <PhoneOn
            key={shown.phone.phoneId}
            here={here}
            phone={shown.phone}
            onEnded={() => void phone.look()}
            onTrouble={phone.onTrouble}
            onWorked={phone.onWorked}
          />
        ) : (
          <>
            <WaitingPhone
              phone={shown.phone}
              power={shown.power === "on" ? "starting" : shown.power}
              install={shown.install}
              isSlow={isSlow}
              onStart={phone.start}
            />
            <div className="phone-controls" aria-hidden="true" />
          </>
        )
    }
  }
  return children({
    toolbar,
    page: (
      <div className="phone-page" data-simulator={shown.kind}>
        {page()}
      </div>
    ),
  })
}
