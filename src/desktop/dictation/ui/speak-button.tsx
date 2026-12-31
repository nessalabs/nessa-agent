import {
  SpeakButton as SpeakButtonBase,
  type SpeakButtonProps,
} from "../../../dictation/ui/speak-button"
import { DesktopIcon } from "../../ui/icons"
import { tooltip } from "../../ui/tooltip"

const microphone = <DesktopIcon name="microphone" />
const hint = (tip: string) => ({ ...tooltip(tip, { side: "above" }) })

export function SpeakButton(props: Pick<SpeakButtonProps, "spoken" | "className">) {
  return <SpeakButtonBase icon={microphone} hint={hint} {...props} />
}
