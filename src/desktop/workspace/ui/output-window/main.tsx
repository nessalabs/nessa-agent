import { TooltipProvider } from "@nessa-ui/react/tooltip"
import { followColorScheme } from "../../../adapters/color-scheme-preference"
import { tooltipRestMs, tooltipWarmMs } from "../../../adapters/use-window-tooltips"
import type { ReactNode } from "react"
import { receiveOutputFile, recordWindowFailure } from "../../../../host"
import { recordedWindow } from "../../../../diagnostics/recorded-window"
import "../../../styles.css"
import { ColorSchemeCodeBlocks } from "../../../ui/color-scheme-code-blocks"
import { OutputWindow } from "./output-window"

const recorded = recordedWindow(recordWindowFailure)

const token = window.location.hash.slice(1)
const root = recorded.rootIn(document.getElementById("root") as HTMLElement)
const render = (window: ReactNode) =>
  root.render(
    <TooltipProvider delayDuration={tooltipRestMs} skipDelayDuration={tooltipWarmMs}>
      <ColorSchemeCodeBlocks>{window}</ColorSchemeCodeBlocks>
    </TooltipProvider>,
  )
followColorScheme()
render(<OutputWindow file={undefined} />)
void receiveOutputFile(token).then(
  (file) => {
    if (file) document.title = file.name
    render(<OutputWindow file={file ?? null} />)
  },
  () => render(<OutputWindow file={null} />),
)
