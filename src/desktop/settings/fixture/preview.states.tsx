import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Settings/With sample data",
  about:
    "Settings pages fed by fixtures, so their full, waiting and failing states show.",
  widths: [1100],
} satisfies Feature

const ready = { height: 760, ready: "#settings-panel" }

export const Views = matrix(
  {
    view: [
      "integrations",
      "agents",
      "linked-devices",
      "accounts",
      "accounts-clouds",
      "accounts-open",
      "webhooks",
      "webhooks-empty",
      "webhooks-disconnected",
      "apps",
    ],
  },
  page(({ view }) => `/settings-preview.html?view=${view}`, ready),
)

export const AgentsAndSkills = matrix(
  { saved: ["some", "many", "empty", "failed"] },
  page(({ saved }) => `/settings-preview.html?view=definitions&saved=${saved}`, ready),
  { name: "Agents and skills" },
)

export const ClaudeRuntime = matrix(
  {
    claude: [
      "ready",
      "missing",
      "unresolved",
      "outdated",
      "blocked",
      "shadowed",
      "invalid",
      "pinned",
      "managed",
    ],
  },
  page(({ claude }) => `/settings-preview.html?view=agents&claude=${claude}`, ready),
  { name: "Claude runtime" },
)

export const AgentsOnARemoteHost = {
  render: page("/settings-preview.html?view=agents&host=studio-mini", ready),
}

export const AgentsNotListed = {
  render: page("/settings-preview.html?view=agents&listed=no", ready),
}

const dialogs = {
  "Create webhook": ["webhooks", ["Create webhook…"]],
  "Nessa Cloud sign-in": ["accounts", ["Sign in…"]],
  "Agent details": ["agents", [/^Claude Code/]],
} as const

const inline = {
  "Revoke a device": ["linked-devices", "Revoke"],
  "Make an app key": ["apps", "Make a key…"],
} as const

export const InlineConfirms = matrix(
  { confirm: Object.keys(inline) as (keyof typeof inline)[] },
  page(({ confirm }) => `/settings-preview.html?view=${inline[confirm][0]}`, ready),
  {
    name: "Inline confirms",
    tags: ["dialog"],
    play: async ({ press }, { confirm }) => press(inline[confirm][1]),
  },
)

export const Dialogs = matrix(
  { dialog: Object.keys(dialogs) as (keyof typeof dialogs)[] },
  page(({ dialog }) => `/settings-preview.html?view=${dialogs[dialog][0]}`, ready),
  {
    tags: ["dialog"],
    play: async ({ press, find }, { dialog }) => {
      for (const label of dialogs[dialog][1]) await press(label)
      await find('[role="dialog"], [role="alertdialog"]')
    },
  },
)

export const ClaudeRuntimeDialog = matrix(
  {
    claude: [
      "missing",
      "unresolved",
      "outdated",
      "blocked",
      "shadowed",
      "invalid",
      "pinned",
      "managed",
    ],
  },
  page(({ claude }) => `/settings-preview.html?view=agents&claude=${claude}`, ready),
  {
    name: "Claude runtime dialog",
    tags: ["dialog", "error"],
    play: async ({ press, find }) => {
      await press(/^Claude Code/)
      await find('[role="dialog"]')
    },
  },
)
