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
import { hostedSignInCancel, hostedSignInListen, hostedSignInWait } from "../../../host"

export const HOSTED_RETURN_CHANNEL = "nessa-hosted-sign-in"

export type HostedReturn = {
  readonly redirectUri: string
  /**
   * The address the provider sent the browser to for the sign-in whose
   * request carries `state`; an answer for any other sign-in is not this
   * one's. Rejects when cancelled.
   */
  wait(state: string): Promise<string>
  cancel(): void
}

export type HostedReturnPort = () => Promise<HostedReturn>

/** The app's loopback return, through the host. */
export function nativeHostedReturn(): HostedReturnPort {
  return async () => {
    const port = await hostedSignInListen()
    let cancelled = false
    return {
      redirectUri: `http://127.0.0.1:${port}/callback`,
      wait: async () => {
        const back = await hostedSignInWait(port)
        if (cancelled) throw new Error("cancelled")
        return back
      },
      cancel: () => {
        cancelled = true
        void hostedSignInCancel(port).catch(() => {})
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
