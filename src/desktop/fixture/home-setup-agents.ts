export const homeSetupProviders: Record<string, string> = {
  claude: "anthropic",
  codex: "openai",
  kiro: "kiro",
}

export const homeSetupAgents = Object.keys(homeSetupProviders)
