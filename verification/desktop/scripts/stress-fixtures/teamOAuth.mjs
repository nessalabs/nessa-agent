import { startFakeTeamOAuth } from "../lib/fake-team-oauth.mjs"

export default {
  name: "teamOAuth",
  needs: [],
  async start() {
    return startFakeTeamOAuth()
  },
}
