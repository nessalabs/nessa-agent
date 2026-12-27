import * as React from "react"

import { playCue, stopCue } from "./sound"

export function useIntroSound(play: boolean) {
  React.useEffect(() => {
    if (!play) return
    playCue("intro")
    return () => stopCue("intro")
  }, [play])
}
