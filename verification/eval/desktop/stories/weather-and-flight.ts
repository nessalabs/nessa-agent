import { weatherAndFlight } from "../weather-and-flight.ts"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "CHATVIEW-041",
    scenario: "weather-and-flight",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  (context) => weatherAndFlight(context, "chromium"),
)
