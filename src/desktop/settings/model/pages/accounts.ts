import type { SettingsPageShape } from "../settings-shape"

export const accountsPage = {
  id: "accounts",
  label: "Accounts",
  scope: "general",
  kind: "workspace",
  group: "Account",
  tabs: [
    {
      id: "accounts",
      label: "Accounts",
      keywords: "sign in github login nessa cloud boat agent37 modal lambda gpu",
      settings: [
        {
          id: "nessa-cloud",
          label: "Nessa Cloud",
          detail: "Webhooks and device relay.",
          keywords:
            "nessa cloud account sign in google apple github email passkey webhooks relay plan usage limits published live time storage sync my artifacts copies backup library",
        },
        {
          id: "github",
          label: "GitHub",
          detail: "Clone, push, and open PRs.",
          keywords: "git repository sign in connect app pull requests",
        },
        {
          id: "voice",
          label: "Voice",
          detail: "Talk to agents using your OpenAI key.",
          keywords: "voice talk speak microphone openai realtime key vault",
          localOnly: true,
        },
        {
          id: "boat",
          label: "Boat",
          detail: "Cloud workspaces using your connected agent subscriptions.",
          keywords: "cloud vm compute workspace sign in chatgpt subscription",
        },
        {
          id: "agent37",
          label: "Agent37",
          detail: "Cloud workspaces on your own Agent37 account.",
          keywords: "cloud vm compute workspace key agent37 instance",
        },
        {
          id: "cloud-choice",
          label: "Default cloud",
          detail: "Used when a project doesn’t specify a cloud.",
          keywords: "cloud vm boat agent37 default provider workspace choose",
        },
        {
          id: "away-keys",
          label: "Claude on new machines",
          detail: "The key an agent signs in with on a machine Nessa makes for a thread.",
          keywords:
            "claude anthropic api key thread subagent cloud vm new machine sign in vault",
          localOnly: true,
        },
        {
          id: "modal",
          label: "Modal",
          detail: "GPU machines on your own Modal account.",
          keywords: "gpu cluster rent machine compute token key",
        },
        {
          id: "lambda",
          label: "Lambda",
          detail: "GPU machines on your own Lambda account.",
          keywords: "gpu cluster rent machine compute api key lambda labs",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
