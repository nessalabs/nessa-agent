import { gateway, mock, story } from "../../src/index.ts"
import { newProjectIsMade } from "../new-project-made.ts"

export default story(
  {
    rule: "NEWPROJ-002",
    scenario: "made-in-a-chosen-folder-in-webkit",
    needs: ["world.local", "world.window.webkit", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  (context) => newProjectIsMade("webkit", context),
)
