import { story } from "../../src/index.ts"
import { deletingReadsGone, runCloudSandboxPlay } from "../sandbox-cloud-play.ts"

export default story(
  {
    rule: "BSBX-010",
    scenario: "boat-provider-racing-and-sweep",
    needs: ["world.local"],
  },
  async ({ seed, abort }) => {
    await runCloudSandboxPlay({
      fake: "boat",
      deployment: "eval-boat",
      chats: "5b0d",
      slot: seed,
      retiredStaysRetired: deletingReadsGone,
      abort,
    })
  },
)
