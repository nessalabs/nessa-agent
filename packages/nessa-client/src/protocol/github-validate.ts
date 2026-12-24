/**
 * The answer of every `github.*` method. Its shape is checked against the
 * product schema where it arrives; this only checks that each part is
 * present exactly in the state that carries it.
 */
import { GithubConnectState, type GithubConnection } from "../generated/product.js"

function invalid(what: string): never {
  throw new Error(`github response has invalid ${what}`)
}

/** The answer to `github.getStatus`, `github.connect`, `github.cancelConnect` and `github.disconnect`. */
export function githubConnection(value: unknown): GithubConnection {
  const item = value as GithubConnection
  const state = item.state
  const present = (key: keyof GithubConnection) => item[key] !== undefined
  if (present("account") !== (state === GithubConnectState.Connected)) invalid("account")
  if (present("code") !== (state === GithubConnectState.Connecting)) invalid("code")
  if (present("last") && state !== GithubConnectState.SignedOut) invalid("last")
  if (present("unrecorded") && state === GithubConnectState.Connecting)
    invalid("unrecorded")
  const live = item.liveEvents
  if (live && (live.gaps > live.repositories || live.enabled !== live.repositories > 0))
    invalid("liveEvents")
  return item
}
