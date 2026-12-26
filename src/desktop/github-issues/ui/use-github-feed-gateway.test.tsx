// @vitest-environment jsdom
import { renderToStaticMarkup } from "react-dom/server"
import { expect, it, vi } from "vitest"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import { GithubFeedProvider } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

it("keeps one feed, with what it remembers, each time the page opens", () => {
  const connected = vi.fn()
  const seen: (GithubFeedGateway | undefined)[] = []
  function Page() {
    seen.push(useGithubFeedGateway())
    return null
  }
  for (let open = 0; open < 2; open += 1)
    renderToStaticMarkup(
      <GithubFeedProvider gateway={connected}>
        <Page />
      </GithubFeedProvider>,
    )
  expect(seen[0]).toBeDefined()
  expect(seen[1]).toBe(seen[0])
  expect(connected).not.toHaveBeenCalled()
})
