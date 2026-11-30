const FILESYSTEM_TESTS = [
  [
    /^(src\/desktop\/|verification\/desktop\/scripts\/).+\.(css|tsx?|mjs)$/,
    ["src/desktop/styles.test.ts"],
  ],
  [
    /^src\/desktop\/.+\.css$/,
    [
      "src/desktop/split-panes/ui/stylesheet.test.ts",
      "src/desktop/ui/header-sliver.test.ts",
      "src/desktop/workspace/ui/chrome/chrome.test.ts",
      "src/desktop/workspace/ui/layouts/layouts.test.tsx",
      "src/desktop/workspace/ui/layouts/list-measure-hold.test.tsx",
      "src/desktop/workspace/ui/layouts/sidebar-row.test.ts",
      "src/desktop/workspace/ui/transcript/approval-request.test.tsx",
    ],
  ],
  [/^src\/composition\/browser\.tsx$/, ["src/composition/browser-surface.test.ts"]],
  [
    /^src\/desktop\/widgets\/app\/sandbox\/proxy\.html$/,
    ["src/desktop/widgets/app/sandbox/serve.test.ts"],
  ],
  [
    /^crates\/nessa-conversation\/tests\/fixtures\/thread-report\.json$/,
    ["src/desktop/workspace/model/thread-report.test.ts"],
  ],
]

export function filesystemTestsFor(paths) {
  return FILESYSTEM_TESTS.flatMap(([input, tests]) =>
    paths.some((file) => input.test(file)) ? tests : [],
  )
}
