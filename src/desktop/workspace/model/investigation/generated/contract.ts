export const investigationFormat = "nessa.investigation/1"

export const investigationLimits = {
  bytes: 524288,
  claims: 24,
  evidence: 8,
  items: 12,
  rows: 12,
  cells: 60,
  line: 240,
  text: 600,
  quote: 1000,
  label: 120,
  claimId: 40,
  path: 4096,
  url: 2000,
  linesAround: 2,
} as const

export const states = ["looking", "found", "likely", "several", "not_found"] as const
export const evidenceKinds = ["quote", "absent", "said"] as const
export const ties = ["tested", "read", "guess"] as const
export const touches = ["nothing", "tests", "app", "production"] as const
export const unseens = ["no_access", "not_kept", "not_looked_at"] as const
export const helps = ["everywhere", "this_problem"] as const
export const wents = ["ok", "bad", "none"] as const
