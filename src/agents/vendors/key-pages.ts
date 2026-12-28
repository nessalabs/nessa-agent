interface KeyPage {
  readonly name: string
  readonly at: string
  readonly hint: string
}

const keyPages: Readonly<Record<string, KeyPage>> = {
  claude: {
    name: "the Claude Console",
    at: "https://platform.claude.com/settings/keys",
    hint: "sk-ant-…",
  },
}

export function keyPage(agent: string): KeyPage | undefined {
  return Object.hasOwn(keyPages, agent) ? keyPages[agent] : undefined
}
