import { useCallback, useState, type CSSProperties, type ReactNode } from "react"
import { useVisibilityPoll } from "../../../clock"
import type { AgentUse } from "../model/agent-touch"
import { isLying } from "../model/held"
import { phoneToWatch, type Phone } from "../model/phones"
import { smallSize, type SmallSize } from "../model/small-size"
import { LivePhone } from "./live-phone"
import type { SimulatorsHere } from "./simulators-context"
import { useLivePhone } from "./use-live-phone"
import { usePhoneList } from "./use-phone-list"
import "./simulator-view.css"
import "./small-phone.css"

const lookMs = 4_000
const nothing = () => {}

type Style = CSSProperties & Record<`--${string}`, string | number>
type Framed = (parts: {
  picture: ReactNode
  isShown: boolean
  size: SmallSize
}) => ReactNode

export function SmallPhone({
  here,
  phoneId,
  agentUse,
  children,
}: {
  here: SimulatorsHere
  phoneId: string
  agentUse: AgentUse | undefined
  children: Framed
}) {
  const [phone, setPhone] = useState<Phone>()
  const lists = usePhoneList(here.source)
  const look = useCallback(async () => {
    const answer = await lists.ask()
    if (!answer) return
    if (answer.ok) setPhone(phoneToWatch(answer.value, phoneId))
    else if (answer.why === "denied") setPhone(undefined)
  }, [lists, phoneId])
  useVisibilityPoll({
    enabled: true,
    immediate: true,
    mode: "after-settle",
    refreshOnFocus: true,
    intervalMs: lookMs,
    onPoll: look,
  })
  return phone ? (
    <PhonePicture
      here={here}
      phone={phone}
      agentUse={agentUse}
      onEnded={() => void look()}
    >
      {children}
    </PhonePicture>
  ) : null
}

function PhonePicture({
  here,
  phone,
  agentUse,
  onEnded,
  children,
}: {
  here: SimulatorsHere
  phone: Phone
  agentUse: AgentUse | undefined
  onEnded: () => void
  children: Framed
}) {
  const { picture, seen, roll } = useLivePhone({ here, phone, onEnded, onFold: nothing })
  const { is } = picture.state
  if (is === "lost" || is === "denied") return null
  const size = smallSize(phone, roll, seen.degrees, picture.size)
  const standing = smallSize(phone, 0, seen.degrees, picture.size)
  const style: Style = {
    "--phone-lying": isLying(roll) ? 1 : 0,
    "--small-wide": `${standing.width}px`,
    "--small-high": `${standing.height}px`,
    "--small-across": `${size.across}px`,
  }
  return children({
    size,
    isShown: picture.size !== undefined,
    picture: (
      <div className="small-phone" style={style}>
        <LivePhone
          here={here}
          phone={phone}
          agentUse={agentUse}
          onInput={nothing}
          onPasted={nothing}
          picture={picture}
          roll={roll}
          fold={seen}
          leafDots={size.across}
        />
      </div>
    ),
  })
}
