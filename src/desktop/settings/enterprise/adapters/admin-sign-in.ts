import { HostedSignIn } from "@nessa/client/internal"
import type { HostedReturnPort } from "../../../devices"
import { cancelledCode } from "../model/admin-call"
import { AdminRefusal, type AdminChangeSteps } from "./enterprise-admin"

export interface AdminProofAsked {
  readonly issuer: string
  readonly clientId: string
  readonly nonce: string
}

export type AdminSignIn = (
  asked: AdminProofAsked,
  steps: AdminChangeSteps,
) => Promise<string>

export function hostedAdminSignIn({
  gatewayUrl,
  now,
  hostedReturn,
  openInBrowser,
  fetch,
}: {
  gatewayUrl: () => string | undefined
  now: () => number
  hostedReturn: HostedReturnPort
  openInBrowser: (url: string) => void
  fetch?: (input: string, init?: RequestInit) => Promise<Response>
}): AdminSignIn {
  return async (asked, { signal, signingIn, signedIn }) => {
    const at = gatewayUrl()
    const signIn =
      at === undefined
        ? undefined
        : await HostedSignIn.forGateway(at, { now, ...(fetch && { fetch }) }).catch(
            failed,
          )
    if (
      signIn?.descriptor.issuer !== asked.issuer ||
      signIn.descriptor.clientId !== asked.clientId
    )
      throw new AdminRefusal("sign_in_unavailable")
    if (signal.aborted) refuse(cancelledCode)
    const back = await hostedReturn().catch(failed)
    const stop = () => back.cancel()
    signal.addEventListener("abort", stop)
    try {
      const { url, request } = await signIn.proofAuthorization(
        back.redirectUri,
        asked.nonce,
      )
      signal.throwIfAborted()
      const answered = back.wait(request.state)
      answered.catch(() => {})
      const open = () => openInBrowser(url)
      signingIn(open)
      open()
      const redirectedTo = await answered
      signedIn()
      return await signIn.proof(request, redirectedTo)
    } catch (error) {
      back.cancel()
      return signal.aborted ? refuse(cancelledCode) : failed(error)
    } finally {
      signal.removeEventListener("abort", stop)
    }
  }
}

function refuse(code: string): never {
  throw new AdminRefusal(code)
}

function failed(error: unknown): never {
  console.warn("[enterprise] the admin sign-in failed", error)
  return refuse("sign_in_failed")
}
