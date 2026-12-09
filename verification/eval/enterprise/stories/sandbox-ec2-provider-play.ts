import { story } from "../../src/index.ts"
import { lateCreateIsUndone, runCloudSandboxPlay } from "../sandbox-cloud-play.ts"

export default story(
  {
    rule: "SBXLIFE-007",
    scenario: "ec2-provider-racing-and-sweep",
    needs: ["world.local"],
  },
  async ({ seed, abort }) => {
    await runCloudSandboxPlay({
      fake: "ec2",
      deployment: "eval-ec2",
      chats: "5b0c",
      slot: seed,
      retiredStaysRetired: lateCreateIsUndone,
      abort,
    })
  },
)
