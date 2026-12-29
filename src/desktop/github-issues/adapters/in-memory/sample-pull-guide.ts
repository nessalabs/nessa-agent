import type { ChangeGuide, GithubPullFile } from "@nessa/client/internal"

const rows = 5

export function sampleGuide(
  title: string,
  files: readonly GithubPullFile[],
): ChangeGuide {
  const long = 200
  const inReadingOrder = [
    ...files.filter(({ additions }) => additions <= long),
    ...files.filter(({ additions }) => additions > long),
  ]
  const refs = inReadingOrder.map(({ path }) => ({ path }))
  const core = refs
    .filter(({ path }) => /\/src\/[^/]+$|\/home\//.test(path))
    .slice(0, rows)
  const named = new Set(core.map(({ path }) => path))
  const tests = refs.filter(({ path }) => /\.test\.\w+$/.test(path) && !named.has(path))
  for (const { path } of tests) named.add(path)
  const others = refs.filter(({ path }) => !named.has(path))
  const parts = [
    {
      title: "What the change does",
      body: "Start here. These files hold the new behaviour, and everything else follows from them.",
      files: core.length > 0 ? core : refs.slice(0, 1),
    },
    ...(tests.length > 0
      ? [
          {
            title: "How it is checked",
            body: "The tests name each rule the change relies on, so they read as a summary of it.",
            files: tests,
          },
        ]
      : []),
  ]
  return {
    overview: {
      title,
      summary: `This pull request changes ${files.length} files. The heart of it is small: read the first part closely, then skim the rest.`,
      points: [
        "The new behaviour lives in one place, and the callers only ask for it.",
        "What used to be remembered in several files is now written down once.",
        "Most of the other files only follow the new names.",
      ],
      flow: {
        before: {
          actors: [
            { id: "caller", label: "Caller" },
            { id: "list", label: "Its own list", mark: "removed" },
          ],
          steps: [
            { from: "caller", to: "list", label: "remember the work" },
            {
              from: "list",
              to: "caller",
              label: "lost when the caller stops",
              reply: true,
            },
          ],
        },
        after: {
          actors: [
            { id: "caller", label: "Caller" },
            { id: "owner", label: "One owner", mark: "new" },
          ],
          steps: [
            { from: "caller", to: "owner", label: "take the work for a while" },
            { from: "owner", to: "caller", label: "yes, until this time", reply: true },
          ],
        },
      },
    },
    parts,
    ...(core.length > 0 && others.length > 0
      ? {
          smaller: {
            summary: "These only follow the new names and settings.",
            groups: [{ label: "Follows the change", files: others }],
          },
        }
      : {}),
  }
}
