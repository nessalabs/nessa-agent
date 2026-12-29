import type { GithubPullFile } from "@nessa/client/internal"

type Row = readonly [" " | "+" | "-", string]

export function hunk(before: number, after: number, rows: readonly Row[], at = "") {
  const count = (left: "+" | "-") => rows.filter(([mark]) => mark !== left).length
  return [
    `@@ -${before},${count("+")} +${after},${count("-")} @@${at && ` ${at}`}`,
    ...rows.map(([mark, text]) => mark + text),
  ].join("\n")
}

export function sampleFile(
  path: string,
  status: GithubPullFile["status"],
  patch: string | undefined,
  more: Partial<GithubPullFile> = {},
): GithubPullFile {
  const rows = (patch ?? "").split("\n")
  return {
    path,
    status,
    additions: rows.filter((row) => row.startsWith("+")).length,
    deletions: rows.filter((row) => row.startsWith("-")).length,
    ...(patch === undefined ? {} : { patch }),
    patchTruncated: false,
    ...more,
  }
}

function added(lines: readonly string[]) {
  return hunk(
    0,
    1,
    lines.map((line) => ["+", line] as const),
  ).replace("@@ -0,0 +1,", "@@ -0,0 +1,")
}

const scheduler = hunk(
  1,
  1,
  [
    [" ", 'import { clock } from "../clock"'],
    ["-", 'import { Queue } from "./queue"'],
    ["+", 'import { Lease, type LeaseId } from "./lease"'],
    ["+", 'import { Queue, type Job } from "./queue"'],
    [" ", ""],
    [" ", "export class Scheduler {"],
    ["-", "  private readonly running = new Set<string>()"],
    ["+", "  private readonly leases = new Map<LeaseId, Lease>()"],
    [" ", ""],
    ["-", "  constructor(private readonly queue: Queue) {}"],
    [
      "+",
      "  constructor(private readonly queue: Queue, private readonly leaseMs = 30_000) {}",
    ],
    [" ", ""],
    ["-", "  async next() {"],
    ["-", "    const job = await this.queue.take()"],
    ["-", "    if (job) this.running.add(job.id)"],
    ["-", "    return job"],
    ["+", "  async next(worker: string): Promise<Lease | undefined> {"],
    ["+", "    const job = await this.queue.take()"],
    ["+", "    if (!job) return undefined"],
    ["+", "    const lease = new Lease(job, worker, clock.now() + this.leaseMs)"],
    ["+", "    this.leases.set(lease.id, lease)"],
    ["+", "    return lease"],
    [" ", "  }"],
    [" ", "}"],
  ],
  "",
)

const lease = added([
  'import type { Job } from "./queue"',
  "",
  "export type LeaseId = string",
  "",
  "export class Lease {",
  "  readonly id: LeaseId",
  "",
  "  constructor(",
  "    readonly job: Job,",
  "    readonly worker: string,",
  "    readonly until: number,",
  "  ) {",
  "    this.id = `${job.id}:${worker}`",
  "  }",
  "",
  "  over(now: number) {",
  "    return now >= this.until",
  "  }",
  "}",
])

function manyHunks(count: number, first: number) {
  return Array.from({ length: count }, (_, at) => {
    const line = first + at * 137
    const name = `case_${String(at).padStart(3, "0")}`
    return hunk(
      line,
      line + at * 2,
      [
        [" ", `  it("${name} keeps the lease while the worker answers", async () => {`],
        [" ", "    const { scheduler, clock } = setup()"],
        ["-", `    const job = await scheduler.next()`],
        ["+", `    const held = await scheduler.next("worker-${at % 7}")`],
        ["+", `    clock.advance(${1000 + at * 250})`],
        ["-", `    expect(job?.id).toBe("${name}")`],
        ["+", `    expect(held?.job.id).toBe("${name}")`],
        ["+", "    expect(held?.over(clock.now())).toBe(false)"],
        [" ", "  })"],
        [" ", ""],
      ],
      `describe("group ${Math.floor(at / 10)}", () => {`,
    )
  }).join("\n")
}

function longTable(rows: number) {
  return added(
    Array.from(
      { length: rows },
      (_, at) =>
        `  { id: ${at + 1}, code: "E${String(at).padStart(5, "0")}", retry: ${at % 3 === 0}, says: "Attempt ${at + 1} was refused by the worker" },`,
    ),
  )
}

const words = [
  "worker",
  "queue",
  "lease",
  "clock",
  "retry",
  "store",
  "metrics",
  "router",
  "ledger",
  "probe",
] as const

function manyFiles(count: number): GithubPullFile[] {
  return Array.from({ length: count }, (_, at) => {
    const word = words[at % words.length] ?? "worker"
    const group = Math.floor(at / words.length)
    const line = 40 + ((at * 37) % 900)
    return sampleFile(
      `services/group-${String(group).padStart(2, "0")}/src/${word}/${word}-handler.ts`,
      "modified",
      hunk(line, line, [
        [" ", `export async function handle${at}(job: Job) {`],
        ["-", "  running.add(job.id)"],
        ["+", "  await lease.renew(job.id)"],
        ["+", `  metrics.count("${word}.renewed")`],
        [" ", "}"],
      ]),
    )
  })
}

export const largePullFiles: readonly GithubPullFile[] = [
  sampleFile("services/scheduler/src/scheduler.ts", "modified", scheduler),
  sampleFile("services/scheduler/src/lease.ts", "added", lease),
  sampleFile(
    "services/scheduler/tests/scheduler.test.ts",
    "modified",
    manyHunks(60, 118_204),
  ),
  sampleFile("services/scheduler/src/error-codes.ts", "added", longTable(700)),
  sampleFile(
    "packages/a-package-with-a-very-long-name/src/features/background-work/adapters/in-memory/implementations/retrying-lease-aware-background-worker-registry.integration.test.ts",
    "renamed",
    hunk(9_998, 10_002, [
      [" ", "// The line numbers grow a digit inside this part."],
      ["-", 'const registry = createRegistry("background")'],
      ["+", 'const registry = createRegistry("background", { leases: true })'],
      [" ", ""],
      [" ", "export { registry }"],
      [
        "+",
        `export const help = "${"A sentence that goes on far past the edge of any window, ".repeat(9)}and then ends."`,
      ],
      ["+", `export const key = "${"a1b2c3d4e5f6".repeat(48)}"`],
      ["+", "\tif (tabs) {\t\treturn\ttrue }"],
      [
        "+",
        "// 説明: 作業者が応答しない場合は再試行します。 مرحبا بالعالم 👩‍👩‍👧‍👦 naïve café",
      ],
    ]),
    {
      previousPath:
        "packages/background/src/retrying-background-worker-registry.integration.test.ts",
    },
  ),
  sampleFile(
    "services/scheduler/README.md",
    "modified",
    `${hunk(3, 3, [
      [" ", "## Leases"],
      ["-", "A worker holds a job until it is done."],
      ["+", "A worker holds a job for 30 seconds and renews it while it works."],
    ])}\n\\ No newline at end of file`,
  ),
  sampleFile(
    "services/scheduler/src/running-set.ts",
    "deleted",
    hunk(1, 0, [
      ["-", "export class RunningSet {"],
      ["-", "  private readonly ids = new Set<string>()"],
      ["-", ""],
      ["-", "  add(id: string) {"],
      ["-", "    this.ids.add(id)"],
      ["-", "  }"],
      ["-", "}"],
    ]),
  ),
  sampleFile("docs/pictures/lease-states.png", "added", undefined),
  sampleFile("services/scheduler/src/lease-names.ts", "renamed", undefined, {
    previousPath: "services/scheduler/src/names.ts",
  }),
  sampleFile("pnpm-lock.yaml", "modified", undefined, {
    additions: 18_412,
    deletions: 9_077,
  }),
  sampleFile("services/scheduler/fixtures/recorded-day.jsonl", "added", longTable(420), {
    additions: 26_000,
    patchTruncated: true,
  }),
  ...manyFiles(260),
].sort((one, other) => (one.path < other.path ? -1 : 1))

export const smallPullFiles: readonly GithubPullFile[] = [
  sampleFile(
    "src/pages/home/hero.tsx",
    "modified",
    hunk(12, 12, [
      [" ", "export function Hero() {"],
      ["-", '  return <img src={hero} className="h-96 object-cover" />'],
      ["+", "  return ("],
      ["+", '    <img src={hero} className="aspect-video w-full object-contain" />'],
      ["+", "  )"],
      [" ", "}"],
    ]),
  ),
  sampleFile(
    "src/pages/home/hero.css",
    "modified",
    hunk(4, 4, [
      [" ", ".hero {"],
      ["-", "  height: 384px;"],
      ["+", "  aspect-ratio: 16 / 9;"],
      [" ", "}"],
    ]),
  ),
]
