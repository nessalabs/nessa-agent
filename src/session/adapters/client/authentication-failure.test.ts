import { expect, it } from "vitest"
import {
  CallFailed,
  isRetryableConnectionError,
  NessaConnectionClosedError,
  NessaCredentialUnavailableError,
  NessaRpcError,
  Refusal,
} from "@nessa/client/internal"
import { isAuthenticationFailure, isSignedOut } from "./authentication-failure"
import { attemptFailure, SessionHealthError } from "./dev-session"
it("separates authentication termination from transport and protocol failures", () => {
  for (const code of [4001, 4002, 4003, 4004])
    expect(isAuthenticationFailure(new NessaConnectionClosedError(code, ""))).toBe(true)
  for (const code of [1006, 1012, 4005, 4010])
    expect(isAuthenticationFailure(new NessaConnectionClosedError(code, ""))).toBe(false)
  expect(isAuthenticationFailure(new NessaRpcError("unauthorized", ""))).toBe(true)
  expect(isAuthenticationFailure(new NessaRpcError("temporarily_unavailable", ""))).toBe(
    false,
  )
})

it("is signed out when the gateway refused the credential, at the handshake or the probe", () => {
  const refused = new NessaRpcError("unauthorized", "")
  expect(isSignedOut(refused)).toBe(true)
  expect(isSignedOut(new NessaConnectionClosedError(4001, ""))).toBe(true)
  expect(isSignedOut(new SessionHealthError("probe", refused))).toBe(true)
})

it("is not signed out for no credential, no answer, another refusal, or a host's sentence", () => {
  // A configuration fault in the desktop app (a gateway URL that is not
  // loopback), which signing in would not repair.
  expect(isSignedOut(new NessaCredentialUnavailableError())).toBe(false)
  expect(isSignedOut(new NessaConnectionClosedError(1006, ""))).toBe(false)
  expect(isSignedOut(new NessaRpcError("temporarily_unavailable", ""))).toBe(false)
  expect(
    isSignedOut(
      new SessionHealthError("probe", new NessaConnectionClosedError(1006, "")),
    ),
  ).toBe(false)
  // The host's refusals cross IPC as sentences (`loadAssignedSurfaceCredential`):
  // which repair they need is not this rule's to guess from the words.
  expect(isSignedOut(new Error("No local surface credential is available."))).toBe(false)
})

it("reads what ended the probe's call: a refused credential, a drop, or no answer", () => {
  const probe = (cause: unknown) => attemptFailure(new SessionHealthError("probe", cause))
  const lostTo = (cause?: unknown) =>
    new CallFailed("server.health", "lost", "no", { cause })
  const dropped = new NessaConnectionClosedError(1006, "")
  const refused = (code: string) => {
    const cause = new NessaRpcError(code, "")
    return new Refusal("server.health", code, "no", { message: "", listed: true, cause })
  }

  expect(isSignedOut(new SessionHealthError("probe", refused("unauthorized")))).toBe(true)
  expect(
    isSignedOut(
      new SessionHealthError("probe", lostTo(new NessaConnectionClosedError(4001, ""))),
    ),
  ).toBe(true)
  expect(isSignedOut(new SessionHealthError("probe", lostTo(dropped)))).toBe(false)
  expect(probe(lostTo(dropped))).toBe(dropped)
  expect(isRetryableConnectionError(probe(refused("temporarily_unavailable")))).toBe(true)
  const unanswered = probe(new CallFailed("server.health", "timed_out", "no"))
  expect(isRetryableConnectionError(unanswered)).toBe(true)
  const unreadable = new CallFailed("server.health", "unreadable", "no", {
    cause: new Error("not a HealthResult"),
  })
  expect(isRetryableConnectionError(probe(unreadable))).toBe(false)
})
