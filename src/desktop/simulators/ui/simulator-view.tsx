import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useElapsed, useNow, useVisibilityPoll } from "../../../clock"
import type { AgentUse } from "../model/agent-touch"
import { flat, sideOf } from "../model/fold"
import type { Trouble } from "../model/phone-session"
import { degreesOf } from "../model/held"
import type { Phone } from "../model/phones"
import { setupOf } from "../model/setup-steps"
import { pictureNote } from "../model/words"
import { LivePhone } from "./live-phone"
import { LookMenu } from "./look-menu"
import { PhoneDock } from "./phone-dock"
import { PhoneMenu } from "./phone-menu"
import { SetupSteps } from "./setup-steps"
import type { SimulatorsHere } from "./simulators-context"
import "./simulator-view.css"
import { useFold } from "./use-fold"
import { useInputs } from "./use-inputs"
import { usePicture, type LivePicture } from "./use-picture"
import { useSeenFold } from "./use-seen-fold"
import { useRoll } from "./use-roll"
import { usePhone } from "./use-phone"
import { WaitingPhone } from "./waiting-phone"

const slowMs = 15_000
const toldMs = 5_000
const fadeLookMs = 200

type ShownPicture = Pick<LivePicture, "state" | "again">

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
  agentUse,
  onEnded,
  onTrouble,
  onWorked,
  onPicture,
  onPhoto,
}: {
  here: SimulatorsHere
  phone: Phone
  agentUse: AgentUse | undefined
  onEnded: () => void
  onTrouble: (trouble: Trouble) => void
  onWorked: (isTouchOn: boolean) => void
  onPicture: (picture: ShownPicture | undefined) => void
  onPhoto: ((photo: Blob) => void) | undefined
}) {
  const { press, paste } = useInputs({
    source: here.source,
    phoneId: phone.phoneId,
    onTrouble,
    onWorked,
  })
  const picture = usePicture({ here, phone, onEnded })
  const { state, again, held, size, photo, painter } = picture
  useEffect(() => onPicture({ state, again }), [state, again, onPicture])
  useEffect(() => () => onPicture(undefined), [onPicture])
  const { model } = phone
  const lit = model?.folds && size ? sideOf(size, model) : undefined
  const folding = useFold(held.hinge, lit === "inside" ? flat : 0, (degrees) =>
    press({ kind: "fold", degrees }),
  )
  const seen = useSeenFold(folding, lit)
  const { isAtRest } = seen
  useLayoutEffect(() => painter.rest(isAtRest), [isAtRest, painter])
  useVisibilityPoll({
    enabled: !isAtRest,
    intervalMs: fadeLookMs,
    refreshOnVisible: false,
    onPoll: painter.look,
  })
  const roll = useRoll(model?.folds ? degreesOf(held.orientation) : held.turn)
  return (
    <>
      <LivePhone
        here={here}
        phone={phone}
        agentUse={agentUse}
        onInput={press}
        onPasted={paste}
        picture={picture}
        roll={roll}
        fold={seen}
      />
      <PhoneDock
        orientation={held.orientation}
        folding={model?.folds ? folding : undefined}
        isShown={state.is === "shown"}
        look={
          <LookMenu source={here.source} phoneId={phone.phoneId} onTrouble={onTrouble} />
        }
        onInput={press}
        onPhoto={
          onPhoto && (() => void photo(roll).then((made) => made && onPhoto(made)))
        }
      />
    </>
  )
}

function useFocusFollows(what: string) {
  const page = useRef<HTMLDivElement>(null)
  const isFollowing = useRef(false)
  useEffect(() => {
    if (!isFollowing.current || !page.current) return
    const focused = document.activeElement
    const isLost = !focused || focused.contains(page.current)
    if (isLost || page.current.contains(focused))
      page.current.querySelector<HTMLElement>("[data-phone-focus]")?.focus()
    else isFollowing.current = false
  }, [what])
  return {
    page,
    follow: () => {
      isFollowing.current = true
    },
  }
}

export function SimulatorView({
  here,
  isChatKnown,
  beside,
  agentUse,
  onBeside,
  onTurnedOff,
  onPhoto,
  children,
}: {
  here: SimulatorsHere
  isChatKnown: boolean
  beside: string | undefined
  agentUse?: AgentUse
  onBeside: (phone: Phone) => Promise<boolean>
  onTurnedOff: (phoneId: string) => void
  onPhoto?: (photo: File) => string
  children: (parts: { toolbar: ReactNode; page: ReactNode }) => ReactNode
}) {
  const phone = usePhone({
    source: here.source,
    isChatKnown,
    beside,
    onBeside,
    onTurnedOff,
  })
  const { shown, trouble, touchOff } = phone
  const [picture, setPicture] = useState<ShownPicture>()
  const [photoTold, setPhotoTold] = useState<string>()
  const note = (picture ? pictureNote(picture.state) : undefined) ?? photoTold
  const isSlow = useIsSlow(shown.kind === "phone" && shown.power === "starting")
  useVisibilityPoll({
    enabled: photoTold !== undefined,
    intervalMs: toldMs,
    refreshOnVisible: false,
    onPoll: () => setPhotoTold(undefined),
  })
  const name = (shown.kind === "phone" && shown.phone?.name) || "iPhone"
  const { page: pageRef, follow } = useFocusFollows(
    shown.kind === "phone" ? shown.power : shown.kind,
  )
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
      <span className="phone-told">
        <span
          className="phone-trouble"
          role="status"
          title={note ?? trouble?.reason ?? trouble?.words}
        >
          {note ?? trouble?.words}
        </span>
        {picture?.state.is === "lost" ? (
          <Button type="button" variant="tinted" size="sm" onClick={picture.again}>
            Try again
          </Button>
        ) : null}
      </span>
    </>
  )
  const touchNotice =
    shown.kind === "phone" &&
    shown.phone &&
    shown.power === "on" &&
    (phone.isRepairing || touchOff) ? (
      <div className="phone-notice">
        <span role="status" title={touchOff?.reason}>
          {phone.isRepairing ? "Repairing touch" : touchOff?.words}
        </span>
        {phone.isRepairing ? null : (
          <Button
            type="button"
            variant="tinted"
            size="sm"
            onClick={() => {
              if (shown.phone) void phone.repair(shown.phone.phoneId)
            }}
          >
            Repair
          </Button>
        )}
      </div>
    ) : null
  const page = () => {
    switch (shown.kind) {
      case "looking":
        return (
          <p className="phone-looking" role="status">
            Looking for phones on this Mac
          </p>
        )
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
                  variant="tinted"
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
            agentUse={shown.phone.phoneId === beside ? agentUse : undefined}
            onEnded={() => void phone.look()}
            onTrouble={(told) => {
              if (shown.phone) phone.onTrouble(shown.phone.phoneId, told)
            }}
            onWorked={(isTouchOn) => {
              if (shown.phone) phone.onWorked(shown.phone.phoneId, isTouchOn)
            }}
            onPicture={setPicture}
            onPhoto={
              onPhoto &&
              ((photo) =>
                setPhotoTold(
                  onPhoto(new File([photo], `${name}.png`, { type: photo.type })),
                ))
            }
          />
        ) : (
          <>
            <WaitingPhone
              phone={shown.phone}
              power={shown.power === "on" ? "starting" : shown.power}
              install={shown.install}
              isAlreadyOn={shown.isAlreadyOn}
              isSlow={isSlow}
              trouble={trouble}
              onStart={() => {
                follow()
                phone.start(shown.phone?.phoneId)
              }}
            />
            <div
              className="phone-controls"
              data-folds={shown.phone?.model?.folds || undefined}
              aria-hidden="true"
            />
          </>
        )
    }
  }
  return children({
    toolbar,
    page: (
      <div ref={pageRef} className="phone-page" data-simulator={shown.kind}>
        {touchNotice}
        {page()}
      </div>
    ),
  })
}
