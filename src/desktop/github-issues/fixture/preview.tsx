import { useSyncExternalStore, type ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { CodeBlockProvider } from "@nessa-ui/react/code-block"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

import { ClockProvider } from "../../../clock"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import { fromGatewayFeed, type RawFeedIssue } from "../model/github-issues-model"
import { GithubFeedProvider } from "../ui/github-issues-context"
import GithubIssuesView from "../ui/github-issues-view"

const now = 1_700_000_000_000
const repository = "mira/atlas-site"

const body = `The hero image is cropped on phones.

\`\`\`mermaid
flowchart TB
  subgraph after [After]
    ask[Page asks for the image] --> fits{Does it fit?}
    fits -->|yes| whole[Shown whole]
    fits -->|no| small[Smaller one is loaded]
  end
\`\`\`

| Screen | Width | Result |
| --- | --- | --- |
| Phone | 390 | cropped |
| Tablet | 820 | whole |

\`\`\`ts
const width = window.innerWidth
\`\`\`

<details>
<summary>How it was measured</summary>

In the browser's device frame.

</details>
`

const issues = [
  "Fix the hero image on small screens",
  "Frost dates come out a week early",
  "Raised bed layout",
].map((title, index): RawFeedIssue => {
  const number = 12 - index
  return {
    number,
    repository,
    title,
    state: "open",
    labels: index === 0 ? ["bug"] : [],
    author: "mira",
    comments: 0,
    createdAtMs: now - (index + 1) * 3_600_000,
    updatedAtMs: now - (index + 1) * 3_600_000,
    url: `https://github.com/${repository}/issues/${number}`,
  }
})

const data = fromGatewayFeed({
  viewerLogin: "mira",
  repositories: [repository],
  issues,
  pullRequests: [],
  moreIssuesIn: [repository],
  morePullRequestsIn: [],
  fetchedAtMs: now,
})

const gateway: GithubFeedGateway = {
  read: async () => ({ ok: true, data }),
  readDescription: async (_, number) => ({
    ok: true,
    description: { body: number === 12 ? body : "", truncated: false },
  }),
  readComments: async () => ({ ok: true, comments: [], truncated: false }),
}

const page = document.documentElement
page.classList.toggle("dark", matchMedia("(prefers-color-scheme: dark)").matches)

function followPage(changed: () => void) {
  const seen = new MutationObserver(changed)
  seen.observe(page, { attributeFilter: ["class"] })
  return () => seen.disconnect()
}

function PageScheme({ children }: { children: ReactNode }) {
  const dark = useSyncExternalStore(followPage, () => page.classList.contains("dark"))
  return <CodeBlockProvider mode={dark ? "dark" : "light"}>{children}</CodeBlockProvider>
}

const root = document.getElementById("root")
if (!root) throw new Error("The preview page has no root")
createRoot(root).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
    <PageScheme>
      <GithubFeedProvider gateway={gateway}>
        <div data-surface="window" className="flex h-full">
          <GithubIssuesView initialData={data} />
        </div>
      </GithubFeedProvider>
    </PageScheme>
  </ClockProvider>,
)
