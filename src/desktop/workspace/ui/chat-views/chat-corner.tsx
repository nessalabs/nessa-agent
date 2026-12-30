import { Suspense, useContext, type ComponentProps, type RefObject } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { SimulatorsContext } from "../../../simulators/ui/simulators-context"
import { hideCompanion, openView } from "../../adapters/store/commands"
import { scrollAs } from "../../adapters/dom/scroll-as"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChatView,
  selectCompanionHidden,
  selectTranscript,
} from "../../adapters/store/selectors"
import { companionNamed, simulatorView } from "../../model/companion"
import { sharedHere } from "../share-people"
import type { CornerPhone } from "./corner-phone"

const cornerPhone = lazySurface<ComponentProps<typeof CornerPhone>>("Live view", () =>
  import("./corner-phone").then((module) => ({ default: module.CornerPhone })),
)

const simulator = { appId: null, view: simulatorView }
export const cornerRoom = { width: 520, height: 560 }

export function ChatCorner({
  sessionId,
  chat,
  scroller,
  onHeight,
}: {
  sessionId: string
  chat: RefObject<HTMLElement | null>
  scroller: RefObject<HTMLElement | null>
  onHeight: (height: number) => void
}) {
  const here = useContext(SimulatorsContext)
  const dispatch = useWorkspaceDispatch()
  const standing = useWorkspaceSelector((state) =>
    companionNamed(selectTranscript(state, sessionId)?.companions, simulator),
  )
  const asked = { sessionId, companion: simulator }
  const isAway = useWorkspaceSelector(
    (state) => selectChatView(state) !== null || selectCompanionHidden(state, asked),
  )
  const isHere = sharedHere(sessionId) !== undefined
  if (!here || standing?.at === undefined || isAway || !isHere) return null
  const focusIcon = () =>
    chat.current
      ?.querySelector<HTMLElement>("[data-companion], [data-companions]")
      ?.focus()
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <cornerPhone.Surface
          key={standing.at}
          here={here}
          phoneId={standing.at}
          title={standing.title}
          agentUse={standing.lastUse}
          onHeight={onHeight}
          onWheel={({ nativeEvent }) => scrollAs(scroller.current, nativeEvent)}
          onOpen={() => {
            focusIcon()
            dispatch(openView({ kind: "companion", ...asked }))
          }}
          onHide={() => {
            focusIcon()
            dispatch(hideCompanion(asked))
          }}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}
