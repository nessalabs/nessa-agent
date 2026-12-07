import { cloudSandboxStep, deletingReadsGone } from "../lib/sandbox-cloud-play.mjs"

export const plan = {
  knob: "sandboxBoats",
  default: 1,
  what: "a team chat's sandbox on the Boat provider against a fake Boat API: racing creates under a lagging listing make one sandbox, a lost answer is uncertain and settles, stop archives and start resumes with the disk kept, snapshot through the runner, restore to the next generation, destroy labels then deletes, a deleted key refused by its replayed answer, a key being deleted reads gone and is refused, a sandbox whose delete Boat refused is destroyed by the sweep, and a leader that gives a lost runner's generation up with the last snapshot and stops its sandbox",
  after: 356,
  needs: ["boatHost"],
  make: (knobs) =>
    Array.from({ length: knobs.sandboxBoats }, (_, slot) => ({
      kind: "sandboxBoat",
      slot,
    })),
}

export default cloudSandboxStep({
  step: "sandboxBoat",
  fixture: "boatHost",
  fake: "boat",
  deployment: "stress-boat",
  chats: "5b0d",
  retiredStaysRetired: deletingReadsGone,
})
