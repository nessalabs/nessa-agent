import {
  GithubRefusalCode,
  refusalAmong,
  type WindowClient,
} from "@nessa/client/internal"
import type { PullAsk, PullRead } from "../../model/pull-checks"

export type ReadsPulls = {
  readonly issues: Pick<WindowClient["issues"], "getGithubPull">
}

const refusalOf = refusalAmong(GithubRefusalCode)

const refused: Partial<Record<GithubRefusalCode, PullRead>> = {
  [GithubRefusalCode.VaultLocked]: { kind: "trouble", why: "locked" },
  [GithubRefusalCode.GithubNotConnected]: { kind: "trouble", why: "signedOut" },
  [GithubRefusalCode.GithubNotFound]: { kind: "trouble", why: "missing" },
  [GithubRefusalCode.GithubRejected]: { kind: "trouble", why: "refused" },
  [GithubRefusalCode.GithubUnreachable]: { kind: "trouble", why: "unreachable" },
  [GithubRefusalCode.Forbidden]: { kind: "notTheirs" },
  [GithubRefusalCode.NotSupported]: { kind: "notTheirs" },
}

export async function readPull(
  { issues }: ReadsPulls,
  { repository, number }: PullAsk,
): Promise<PullRead> {
  try {
    const { pull, checksComplete } = await issues.getGithubPull({ repository, number })
    const { title, state, checks, checkRuns } = pull
    return {
      kind: "read",
      pull: {
        title,
        state,
        checks,
        runs: checkRuns.map(({ name, status }) => ({ name, status })),
        everyCheckTold: checksComplete,
      },
    }
  } catch (cause) {
    const code = refusalOf(cause)
    const said = code === undefined ? undefined : refused[code]
    if (said) return said
    throw cause
  }
}
