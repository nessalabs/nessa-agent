import { ProviderSignInCard } from "../../../../provider-authentication/ui/provider-sign-in"
import type { SignInAgent } from "../../../../provider-authentication/model/recovery"
import { useCallback } from "react"
import {
  providerLoginAvailable,
  sendMessage,
  signInToProvider,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"

/** The workspace supplies the shared card's sign-in, this computer's external
 * login, and Try again, which sends the refused words as a new message. */
export function ProviderSignIn({
  provider,
  sessionId,
  refusedText,
}: {
  provider: SignInAgent
  sessionId: string
  refusedText?: string
}) {
  const dispatch = useWorkspaceDispatch()
  const canSignIn = useCallback(
    (chosen: SignInAgent) => dispatch(providerLoginAvailable(chosen)),
    [dispatch],
  )
  const signIn = useCallback(
    (chosen: SignInAgent) => dispatch(signInToProvider(chosen)),
    [dispatch],
  )
  const retry = useCallback(
    () =>
      dispatch(sendMessage({ sessionId, text: refusedText ?? "", initiator: "person" })),
    [dispatch, sessionId, refusedText],
  )
  return (
    <ProviderSignInCard
      provider={provider}
      onSignIn={signIn}
      canSignIn={canSignIn}
      onRetry={refusedText === undefined ? undefined : retry}
    />
  )
}
