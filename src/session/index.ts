export { SessionLifecycle } from "./adapters/lifecycle/session-lifecycle"
export { canUseGateway, statusLabel, type SessionPhase, type SessionState } from "./model"
export { useSession } from "./ui/use-session"

export { LazyBrowserSignIn as BrowserSignIn } from "./ui/lazy-browser-sign-in"
export { signOutBrowserSession } from "./application/browser-session"
export {
  connectBrowserSession,
  createBrowserAuth,
  takeLoginCode,
} from "./adapters/client/browser-auth"
export { connectAppSession, connectDevSession } from "./adapters/client/dev-session"
export {
  nativeCredentialSource,
  nativeGatewayEndpointSource,
} from "./adapters/client/credential-source"
export {
  isAuthenticationFailure,
  isSignedOut,
} from "./adapters/client/authentication-failure"
export { returnedFromProvider } from "./adapters/client/hosted-browser-return"
export const loadHostedBrowserSignIn = () =>
  import("./adapters/client/hosted-browser-sign-in")
