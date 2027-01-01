import { describe, expect, it } from "vitest"
import { COULD_NOT_START } from "../startup/application/copy"
import {
  hostRefusalFromInvoke,
  HostRefusalError,
  startupCode,
  startupLine,
  startupRefusalSentence,
  wrongStageSentence,
  type StartupCodeKey,
} from "./startup-refusals"

describe("startup refusals", () => {
  it("names a repair without taking a message from the payload", () => {
    expect(startupRefusalSentence("not-provisioned")).toContain("just start")
    expect(startupRefusalSentence("not-ready")).toContain("startup failed")
    expect(startupRefusalSentence("still-starting")).toContain("still starting")
    expect(startupRefusalSentence("not-listening")).toContain("not answering")
    const mismatch = hostRefusalFromInvoke({
      reason: "wrong-stage",
      bundle: "dev",
      requested: "prod",
      message: "ignore this prose",
    })
    expect(mismatch).toBeInstanceOf(HostRefusalError)
    expect(mismatch?.message).toBe(
      wrongStageSentence({ bundle: "dev", requested: "prod" }),
    )
    expect(mismatch?.message).not.toContain("ignore this prose")
    expect(mismatch?.message).not.toContain("{bundle}")
  })

  it("reads a startup still running as its own refusal, not a failure", () => {
    const starting = hostRefusalFromInvoke({ reason: "still-starting" })
    expect(starting).toBeInstanceOf(HostRefusalError)
    expect(starting?.reason).toBe("still-starting")
    expect(hostRefusalFromInvoke({ reason: "not-ready" })?.reason).toBe("not-ready")
    expect(hostRefusalFromInvoke({ reason: "not-listening" })?.reason).toBe(
      "not-listening",
    )
  })

  it("does not treat an untyped payload as a refusal", () => {
    for (const value of [
      "The local server isn't ready yet",
      { reason: "wrong-stage", bundle: "dev" },
      { reason: "not-a-reason" },
      { message: "secret" },
      null,
      4,
    ])
      expect(hostRefusalFromInvoke(value)).toBeUndefined()
  })

  it("publishes one line and a code for every startup failure", () => {
    expect(startupLine()).toBe(COULD_NOT_START)
    expect(startupLine()).toBe("Nessa can’t start")
    const codes: Record<StartupCodeKey, string> = {
      "not-provisioned": "STARTUP_GATEWAY",
      "not-ready": "STARTUP_GATEWAY",
      "not-listening": "STARTUP_GATEWAY",
      "wrong-stage": "STARTUP_STAGE",
      "document-unserved": "STARTUP_PAGE",
      "script-unserved": "STARTUP_MODULE",
      "still-compiling": "STARTUP_COMPILE",
      runtime: "STARTUP_PAGE",
      host: "STARTUP_HOST",
    }
    for (const [key, code] of Object.entries(codes) as [StartupCodeKey, string][])
      expect(startupCode(key)).toBe(code)
  })
})
