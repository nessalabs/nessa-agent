import { describe, expect, it } from "vitest"
import { splitGithubMarkdown } from "./github-markdown"

describe("splitGithubMarkdown", () => {
  it("strips hidden reference links and converts Vercel bot HTML table into clean GFM", () => {
    const vercelComment = [
      "[vc]: #eLtW2c2m9nt2mlAoWfoIXOpTtCOixBb795pFs2BfJO8=:eyJpc01vbm9yZXBvIjp0cnVlLCJ0eXBlIjoiZ2l0aHViIn0=",
      "The latest updates on your projects. Learn more about [Vercel for GitHub](https://vercel.com/docs).",
      "",
      "| Project | Deployment | Actions | Updated |",
      "| :--- | :--- | :--- | :--- |",
      '| <a href="https://vercel.com/saurav/nessa-cloud"><sup><img src="https://vercel.com/api/www/avatar" alt="" /></sup></a> [nessa-cloud](https://vercel.com/saurav/nessa-cloud) | [Ready](https://vercel.com/ready) | [Preview](https://preview.vercel.app) | <relative-time datetime="2026-12-13T03:54:08.418Z">Dec 13, 2026 3:54am UTC</relative-time> |',
      "",
      '<a href="https://vercel.com/vercel-agent/request-review" rel="noreferrer"><picture><source media="(prefers-color-scheme: dark)" srcset="https://agents.vercel.sh/dark.svg"><img src="https://agents.vercel.sh/light.svg" alt="Request Review"></picture></a>',
    ].join("\n")

    const segments = splitGithubMarkdown(vercelComment)
    expect(segments).toHaveLength(1)
    expect(segments[0]?.kind).toBe("markdown")
    if (segments[0]?.kind === "markdown") {
      expect(segments[0].text).not.toContain("[vc]:")
      expect(segments[0].text).not.toContain("<relative-time")
      expect(segments[0].text).not.toContain("<picture")
      expect(segments[0].text).toContain("Dec 13, 2026 3:54am UTC")
      expect(segments[0].text).toContain(
        "[Request Review](https://vercel.com/vercel-agent/request-review)",
      )
      expect(segments[0].text).toContain("| Project | Deployment | Actions | Updated |")
    }
  })

  it("strips HTML comments and extracts collapsible details blocks from Codex bot comments", () => {
    const codexComment = [
      "<!-- codex-pull-request-review-summary -->",
      '<!-- codex-review-state:v1 {"code_review":{"commit_sha":"abc"}} -->',
      "<details><summary><strong>Codex Review Summary</strong>: ❌ Failed</summary>",
      "",
      "This comment shows the latest Codex review activity on this pull request.",
      "",
      "| Review | Status |",
      "| --- | --- |",
      "| Code Review | ❌ Failed |",
      "</details>",
    ].join("\n")

    const segments = splitGithubMarkdown(codexComment)
    expect(segments).toHaveLength(1)
    expect(segments[0]?.kind).toBe("details")
    if (segments[0]?.kind === "details") {
      expect(segments[0].summary).toBe("**Codex Review Summary**: ❌ Failed")
      expect(segments[0].body).toContain("| Review | Status |")
      expect(segments[0].body).not.toContain("codex-review-state")
    }
  })
})
