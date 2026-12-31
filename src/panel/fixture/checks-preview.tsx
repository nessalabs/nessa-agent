import { useMemo } from "react"
import { createPullChecks, PullChecksProvider, type PullRead } from "../../conversation"
import { ChatPreview } from "./chat-preview"

type Facts = Extract<PullRead, { kind: "read" }>["pull"]
type Runs = Facts["runs"]

const title = "Put the composer on one line"
const long =
  "fix(desktop): keep the composer’s model name, its microphone and the drafts on one line in every window"

const runs = (
  pass: number,
  fail: number,
  pending: number,
  now = "Browser tests",
): Runs => [
  ...Array.from({ length: pass }, (_, at) => ({
    name: `Passed ${at}`,
    status: "pass" as const,
    detail: "Successful",
  })),
  ...Array.from({ length: fail }, (_, at) => ({
    name: `Failed ${at}`,
    status: "fail" as const,
    detail: "Failed",
  })),
  ...Array.from({ length: pending }, () => ({
    name: now,
    status: "pending" as const,
    detail: "Running",
  })),
]

const read = (given: Partial<Facts>): PullRead => ({
  kind: "read",
  pull: {
    title,
    state: "open",
    checks: "pending",
    runs: [],
    everyCheckTold: true,
    ...given,
  },
})

const samples: Readonly<Record<string, PullRead>> = {
  running: read({ runs: runs(9, 0, 5) }),
  "running-long": read({
    title: long,
    checks: "fail",
    runs: runs(37, 2, 9, "Window tests, shard 3 of 4 (WebKit)"),
  }),
  "running-many": read({ runs: runs(60, 0, 4), everyCheckTold: false }),
  passed: read({ checks: "pass", runs: runs(14, 0, 0) }),
  failed: read({ title: long, checks: "fail", runs: runs(12, 2, 0) }),
  none: read({}),
  merged: read({ state: "merged", checks: "pass", everyCheckTold: false }),
  "signed-out": { kind: "trouble", why: "signedOut" },
  "not-theirs": { kind: "notTheirs" },
}

export const checksFor = (name: string) => ({
  checks: createPullChecks({
    elapsed: () => performance.now(),
    after: (_, run) => {
      const timer = setTimeout(run, 0)
      return () => clearTimeout(timer)
    },
  }),
  placeOf: () => ({
    gateway: "preview",
    read: () => {
      const said = samples[name]
      return said ? Promise.resolve(said) : new Promise<PullRead>(() => {})
    },
  }),
})

export function ChecksPreview({ name }: { name: string }) {
  const reads = useMemo(() => checksFor(name), [name])
  return (
    <PullChecksProvider value={reads}>
      <ChatPreview
        asked="tell me when the checks on my PR pass"
        answered="Watching. You can close this."
        running={false}
        shows={{
          views: [
            {
              viewId: "0123456789abcdef0123456789abcdef",
              version: "1.0",
              state: name === "ended" ? "ended" : "open",
              kind: "checks",
              checks: { repository: "nessalabs/nessa-agent", number: 3408 },
              fallback: "The checks passed and it was merged.",
            },
          ],
        }}
      />
    </PullChecksProvider>
  )
}
