/**
 * Where a hosted organization gateway's identity provider sends the person
 * back to after they sign in, and how the window hears it. The window opens
 * the provider in the person's browser with `redirectUri`, then `wait`s for
 * the address the provider sent the browser to (the code and state; the
 * window exchanges the code itself with its PKCE verifier).
 *
 * - In the app: a loopback port the host opens for this one sign-in
 *   (`src-tauri/src/hosted_sign_in.rs`, RFC 8252 §7.3).
 * - In a browser: a page on the window's own origin (`hosted-return.html`)
 *   that posts its address on a channel the window listens to.
 */
import type { HostedRedirectProbe } from "@nessa/client/internal"
import hostedReturnDefaults from "../../../../protocol/defaults/hosted-sign-in-return.json"
import {
  hostedSignInCancel,
  hostedSignInListen,
  hostedSignInProbeRedirect,
  hostedSignInWait,
  type HostedSignInListener,
} from "../../../host"

export const HOSTED_RETURN_CHANNEL = "nessa-hosted-sign-in"
export const HOSTED_RETURN_PORT = hostedReturnDefaults.loopbackPort

export function hostedLoopbackRedirectUri(port: number): string {
  return `http://${hostedReturnDefaults.loopbackHost}:${port}${hostedReturnDefaults.callbackPath}`
}

export const HOSTED_RETURN_REDIRECT_URI = hostedLoopbackRedirectUri(HOSTED_RETURN_PORT)

export type HostedReturn = {
  readonly redirectUri: string
  readonly probeRedirect?: HostedRedirectProbe
  wait(state: string): Promise<string>
  cancel(): void
}

export type HostedReturnPort = () => Promise<HostedReturn>

function translateHostError(error: unknown): Error {
  const code = error instanceof Error ? error.message : String(error)
  const { errors } = hostedReturnDefaults
  if (code === errors.portInUse)
    return new Error(
      `Sign-in needs local port ${HOSTED_RETURN_PORT}, which another app is using. Close it and try again.`,
      { cause: error },
    )
  if (code === errors.timedOut)
    return new Error("Sign-in timed out before the browser returned. Try again.", {
      cause: error,
    })
  if (code === errors.cancelled) return new Error("cancelled", { cause: error })
  if (
    code === errors.unavailable ||
    code === errors.notListening ||
    code === errors.untrustedCaller
  )
    return new Error("Nessa could not listen for the sign-in return. Try again.", {
      cause: error,
    })
  return error instanceof Error
    ? error
    : new Error(code || "Sign-in failed.", { cause: error })
}

export function nativeHostedReturn(): HostedReturnPort {
  return async () => {
    let listener: HostedSignInListener
    try {
      listener = await hostedSignInListen()
    } catch (error) {
      throw translateHostError(error)
    }
    let cancelled = false
    return {
      redirectUri: hostedLoopbackRedirectUri(listener.port),
      probeRedirect: hostedSignInProbeRedirect,
      wait: async (state) => {
        if (cancelled) throw new Error("cancelled")
        try {
          const back = await hostedSignInWait(listener.id, state)
          if (cancelled) throw new Error("cancelled")
          return back
        } catch (error) {
          if (cancelled) throw new Error("cancelled", { cause: error })
          throw translateHostError(error)
        }
      },
      cancel: () => {
        cancelled = true
        void hostedSignInCancel(listener.id).catch(() => {})
      },
    }
  }
}

/** A browser window's return: a page on its own origin. */
export function browserHostedReturn(origin: string): HostedReturnPort {
  return async () => {
    const channel = new BroadcastChannel(HOSTED_RETURN_CHANNEL)
    let stop: (reason: Error) => void = () => {}
    let expect: (state: string) => void = () => {}
    const back = new Promise<string>((resolve, reject) => {
      stop = reject
      expect = (state) => {
        channel.onmessage = (event: MessageEvent<unknown>) => {
          if (typeof event.data !== "string" || !event.data.startsWith(origin)) return
          if (new URL(event.data).searchParams.get("state") !== state) return
          channel.close()
          resolve(event.data)
        }
      }
    })
    back.catch(() => {})
    return {
      redirectUri: `${origin}/hosted-return.html`,
      wait: (state) => {
        expect(state)
        return back
      },
      cancel: () => {
        channel.close()
        stop(new Error("cancelled"))
      },
    }
  }
}
