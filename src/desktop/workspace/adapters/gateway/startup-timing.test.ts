import { describe, expect, it } from "vitest"

import timing from "../../../../host/startup-timing.json"
import { defaultGatewayTiming } from "./gateway-source"

describe("the host's hold of the desktop window's read", () => {
  it("fits twice in one connect's call budget", () => {
    expect(timing.desktopStartupWaitMs).toBeGreaterThan(0)
    expect(2 * timing.desktopStartupWaitMs).toBeLessThan(defaultGatewayTiming.callMs)
  })
})
