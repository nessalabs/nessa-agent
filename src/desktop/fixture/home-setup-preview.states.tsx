import { matrix, page, type Feature } from "@nessalabs/lightbox"
import { homeSetupAgents } from "./home-setup-agents"

export default {
  title: "Onboarding/Home setup",
  about: "Setting an agent up from Home, for each agent's provider.",
  widths: [1100],
} satisfies Feature

export const PerAgent = matrix(
  { agent: homeSetupAgents },
  page(({ agent }) => `/home-setup-preview.html?agent=${agent}`, {
    height: 760,
    ready: "#root > *",
  }),
)
