import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useElapsed, useNow, useVisibilityPoll } from "../../../clock"
import type { AgentUse } from "../model/agent-touch"
import { elapsedText } from "../../model/elapsed"
import { filmEnding } from "../model/film"
import { heldUpright } from "../model/held"
import type { Trouble } from "../model/phone-session"
import type { Phone } from "../model/phones"
import { setupOf } from "../model/setup-steps"
import { nameOf, wordsOf } from "../model/things"
import { pictureNote } from "../model/words"
import { LivePhone } from "./live-phone"
import { LookMenu } from "./look-menu"
import { PhoneDock } from "./phone-dock"
import { PhoneMenu } from "./phone-menu"
import { SetupSteps } from "./setup-steps"
import type { SimulatorsHere } from "./simulators-context"
import "./simulator-view.css"
import { useFilm } from "./use-film"
import { useInputs } from "./use-inputs"
import { usePointing } from "./use-pointing"
import { useLivePhone, type Pose } from "./use-live-phone"
import type { LivePicture } from "./use-picture"
import { usePhone } from "./use-phone"
import { WaitingPhone } from "./waiting-phone"

const slowMs = 15_000
const toldMs = 5_000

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
  pose,
  onPose,
  onEnded,
  onTrouble,
  onWorked,
  onPicture,
  onPhoto,
  onFilm,
  onFilming,
  onPointed,
  onPointing,
}: {
  here: SimulatorsHere
  phone: Phone
  agentUse: AgentUse | undefined
  pose: Pose | undefined
  onPose: (pose: Pose) => void
  onEnded: () => void
  onTrouble: (trouble: Trouble) => void
  onWorked: (isTouchOn: boolean) => void
  onPicture: (picture: ShownPicture | undefined) => void
  onPhoto: ((photo: Blob) => void) | undefined
  onFilm: ((video: Blob | undefined) => void) | undefined
  onFilming: (ms: number | undefined) => void
  onPointed: ((words: string) => void) | undefined
  onPointing: (hint: string | undefined) => void
}) {
  const { press, paste } = useInputs({
    source: here.source,
    phoneId: phone.phoneId,
    onTrouble,
    onWorked,
  })
  const { picture, folding, seen, roll } = useLivePhone({
    here,
    phone,
    onEnded,
    onFold: (degrees) => press({ kind: "fold", degrees }),
    pose,
  })
  const posed = useRef(onPose)
  posed.current = onPose
  useEffect(() => posed.current({ degrees: seen.degrees, roll }), [seen.degrees, roll])
  const { state, again, held, photo, film } = picture
  const filming = useFilm({ roll, begin: film, onFilm: (video) => onFilm?.(video) })
  useEffect(() => onFilming(filming.ms), [filming.ms, onFilming])
  useEffect(() => () => onFilming(undefined), [onFilming])
  const pointing = usePointing({
    source: here.source,
    phoneId: phone.phoneId,
    drawnAs: `${roll} ${picture.size?.width} ${picture.size?.height}`,
    onPicked: (pointed) => onPointed?.(wordsOf(pointed, phone.name)),
  })
  const hint = pointing.isOn
    ? pointing.pointed
      ? nameOf(pointing.pointed)
      : "Click something"
    : undefined
  useEffect(() => onPointing(hint), [hint, onPointing])
  useEffect(() => () => onPointing(undefined), [onPointing])
  useEffect(() => onPicture({ state, again }), [state, again, onPicture])
  useEffect(() => () => onPicture(undefined), [onPicture])
  return (
    <>
      <LivePhone
        here={here}
        phone={phone}
        agentUse={agentUse}
        onInput={press}
        onPasted={paste}
        picture={picture}
        pointing={pointing}
        roll={roll}
        fold={seen}
      />
      <PhoneDock
        orientation={held?.orientation ?? heldUpright.orientation}
        folding={phone.model?.folds ? folding : undefined}
        isShown={state.is === "shown"}
        look={
          <LookMenu source={here.source} phoneId={phone.phoneId} onTrouble={onTrouble} />
        }
        onInput={press}
        onPhoto={
          onPhoto && (() => void photo(roll).then((made) => made && onPhoto(made)))
        }
        filming={onFilm && filming}
        pointing={onPointed && pointing}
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
  onPointed,
  children,
}: {
  here: SimulatorsHere
  isChatKnown: boolean
  beside: string | undefined
  agentUse?: AgentUse
  onBeside: (phone: Phone) => Promise<boolean>
  onTurnedOff: (phoneId: string) => void
  onPhoto?: (photo: File) => string
  onPointed?: (words: string) => string
  children: (parts: { toolbar: ReactNode; page: ReactNode }) => ReactNode
}) {
  const phone = usePhone({
    source: here.source,
    isChatKnown,
    beside,
    onBeside,
    onTurnedOff,
  })
  const { shown, trouble } = phone
  const seenPoses = useRef(new Map<string, Pose>())
  const [picture, setPicture] = useState<ShownPicture>()
  const [photoTold, setPhotoTold] = useState<string>()
  const [filmedMs, setFilmedMs] = useState<number>()
  const onFilming = useCallback((ms: number | undefined) => {
    setFilmedMs(ms)
    if (ms === 0) setPhotoTold(undefined)
  }, [])
  const [hint, setHint] = useState<string>()
  const isPointing = hint !== undefined
  useEffect(() => {
    if (isPointing) setPhotoTold(undefined)
  }, [isPointing])
  const note = (picture ? pictureNote(picture.state) : undefined) ?? hint ?? photoTold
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
          isOn={shown.phone.power === "on" && shown.power !== "stopping"}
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
        {filmedMs === undefined || note || trouble ? null : (
          <span className="phone-recording">Recording {elapsedText(0, filmedMs)}</span>
        )}
        {picture?.state.is === "lost" ? (
          <Button type="button" variant="tinted" size="sm" onClick={picture.again}>
            Try again
          </Button>
        ) : null}
      </span>
    </>
  )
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
            pose={shown.phone && seenPoses.current.get(shown.phone.phoneId)}
            onPose={(pose) => {
              if (shown.phone) seenPoses.current.set(shown.phone.phoneId, pose)
            }}
            onTrouble={(told) => {
              if (told.isTouchOff) follow()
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
            onFilming={onFilming}
            onPointing={setHint}
            onPointed={onPointed && ((words) => setPhotoTold(onPointed(words)))}
            onFilm={
              onPhoto &&
              ((video) =>
                setPhotoTold(
                  video
                    ? onPhoto(
                        new File([video], `${name}.${filmEnding(video.type)}`, {
                          type: video.type,
                        }),
                      )
                    : "Couldn’t record the phone",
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
              isTouchLost={shown.isTouchLost}
              pose={seenPoses.current.get(shown.phone?.phoneId ?? "")}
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
        {page()}
      </div>
    ),
  })
}
