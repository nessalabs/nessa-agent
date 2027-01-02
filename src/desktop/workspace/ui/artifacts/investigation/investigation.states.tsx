import { type Feature, type State } from "@nessalabs/lightbox"
import { useState } from "react"
import {
  readInvestigation,
  type Investigation,
} from "../../../model/investigation/investigation"
import { sampleFailingChecks } from "../../../testing"
import { InvestigationArtifact, InvestigationView } from "./investigation-artifact"
import "../artifacts.css"

export default {
  title: "Artifacts/Investigation",
  about:
    "An investigation: what the agent looks at now, its answer, and the chain from what was seen down to its causes, where every line opens to its evidence.",
  widths: [1100, 640, 400],
} satisfies Feature

const found: Investigation = (() => {
  const read = readInvestigation(sampleFailingChecks)
  if (!read) throw new Error("the sample investigation cannot be read")
  return read
})()

const open: Investigation = {
  ...found,
  answer: undefined,
  tried: undefined,
  secondLook: undefined,
  next: undefined,
}

const looking: Investigation = {
  ...open,
  state: "looking",
  now: "what changed just before 06:36",
  summary: undefined,
  claims: found.claims
    .slice(0, 2)
    .map((claim) =>
      claim.id === "refused"
        ? { ...claim, becauseOf: [], tie: undefined, tieNote: undefined }
        : claim,
    ),
  ruledOut: [],
  notSeen: [],
  looseEnds: [],
  improve: [],
}

const started: Investigation = {
  question: found.question,
  state: "looking",
  now: "the log of the last failed run",
  claims: [],
  ruledOut: [],
  ideas: [],
  notSeen: [],
  looseEnds: [],
  improve: [],
}

const likely: Investigation = {
  ...open,
  answer: found.answer,
  next: found.next,
  state: "likely",
  claims: found.claims.map((claim) =>
    claim.id === "refused"
      ? {
          ...claim,
          tie: "guess",
          tieNote: "both changed in the same hour.",
          evidence: [
            ...claim.evidence,
            {
              kind: "quote",
              text: "2 projects were left out",
              url: "https://example.com/a",
            },
            { kind: "said", text: "4 of 4 runs since 06:36, and 0 of 3 before." },
            { kind: "quote", text: "the list is empty", path: "logs/add-a-computer.log" },
          ],
        }
      : claim,
  ),
}

const several: Investigation = {
  ...likely,
  state: "several",
  claims: [
    ...likely.claims,
    {
      id: "slow",
      say: "The checks also take twice as long.",
      becauseOf: ["retries", "never-given"],
      tie: "guess",
      evidence: [{ kind: "said", text: "12 minutes before, 25 after." }],
    },
    {
      id: "retries",
      say: "Each check is tried twice.",
      becauseOf: [],
      evidence: [{ kind: "said", text: "Read in the settings of the checks." }],
    },
  ],
}

const notFound: Investigation = {
  ...looking,
  state: "not_found",
  now: undefined,
  summary: "The list of projects is refused, but not since which change.",
  ideas: [
    {
      say: "A change made one field required",
      wouldSettle: "Compare the list before and after 06:36.",
      evidence: found.claims[1]?.evidence ?? [],
    },
    { say: "The made-up projects are older than the app expects", evidence: [] },
  ],
  notSeen: [{ what: "The code", why: "no_access", matters: "It could name the change." }],
  next: { do: "Give an agent the code as well, and ask again.", touches: "nothing" },
}

const nothing = () => {}

function Frame({ children }: { children: React.ReactNode }) {
  return (
    <div className="artifact-pane-body" style={{ height: 860 }}>
      {children}
    </div>
  )
}

function view(
  investigation: Investigation,
  initial: readonly string[] = [],
  isRunning = false,
): State {
  return {
    render: () => (
      <Frame>
        <InvestigationView
          investigation={investigation}
          isRunning={isRunning}
          initial={initial}
          onOpenLink={nothing}
          onAsk={nothing}
        />
      </Frame>
    ),
  }
}

export const Found = view(found)
export const OpenedToTheLog = view(found, ["claim empty", "claim never-given"])
export const EverythingOpen = view(found, [
  "ruled out",
  "not seen",
  "loose ends",
  "improve",
  "second look",
])
export const Started = view(started, [], true)
export const Looking = view(looking, [], true)
export const LeftUnfinished = view(looking)
export const Likely = view(likely, ["claim refused"])
export const SeveralCauses = view(several, ["claim refused", "claim refused more"])
export const NotFound = view(notFound, ["idea A change made one field required"])

export const Unreadable: State = {
  render: () => (
    <Frame>
      <InvestigationArtifact text="{}" isRunning={false} onOpenLink={nothing} />
    </Frame>
  ),
}

function NextVersion() {
  const [investigation, setInvestigation] = useState(looking)
  return (
    <Frame>
      <button type="button" data-next-version="" onClick={() => setInvestigation(found)}>
        Next version
      </button>
      <InvestigationView investigation={investigation} isRunning onOpenLink={nothing} />
    </Frame>
  )
}

export const KeepsALineOpen: State = {
  render: () => <NextVersion />,
  play: async ({ canvas, check }) => {
    const settle = () => new Promise((resolve) => setTimeout(resolve, 60))
    const line = () =>
      canvas.querySelector<HTMLElement>('[data-investigation-line="claim empty"] button')
    line()?.click()
    await settle()
    canvas.querySelector<HTMLElement>("[data-next-version]")?.click()
    await settle()
    check(
      "The opened line is still open in the next version",
      line()?.getAttribute("aria-expanded") === "true" &&
        canvas.querySelector('[data-investigation="found"]') !== null,
    )
  },
}
