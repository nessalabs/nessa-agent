import { cloudSandboxStep, lateCreateIsUndone } from "../lib/sandbox-cloud-play.mjs"

export const plan = {
  knob: "sandboxEc2s",
  default: 1,
  what: "a team chat's sandbox on the EC2 provider against a fake EC2 API: racing creates under a lagging listing make one instance, a lost answer is uncertain and settles, stop and start, snapshot through the runner, restore to the next generation, destroy, a retired key refused even when EC2 forgot its token, and a leader that gives a lost runner's generation up with the last snapshot and stops its instance",
  after: 355,
  needs: ["ec2Host"],
  make: (knobs) =>
    Array.from({ length: knobs.sandboxEc2s }, (_, slot) => ({
      kind: "sandboxEc2",
      slot,
    })),
}

export default cloudSandboxStep({
  step: "sandboxEc2",
  fixture: "ec2Host",
  fake: "ec2",
  deployment: "stress-ec2",
  chats: "5b0c",
  retiredStaysRetired: lateCreateIsUndone,
})
