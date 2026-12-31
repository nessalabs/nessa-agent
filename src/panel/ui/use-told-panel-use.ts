import * as React from "react"

import { isPanelInUse } from "../model/in-use"

export function useToldPanelUse(
  conversations: Parameters<typeof isPanelInUse>[0],
  tell: ((inUse: boolean) => Promise<void>) | undefined,
): void {
  const inUse = isPanelInUse(conversations)
  React.useEffect(() => {
    void tell?.(inUse).catch((error: unknown) =>
      console.warn("The app was not told whether the panel is in use", error),
    )
  }, [tell, inUse])
}
