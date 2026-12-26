import type { AwsProfile } from "@nessa/client/internal"

const drawings = {
  person: (
    <>
      <circle cx="10" cy="7" r="3" />
      <path d="M4.5 16.500c.5-3 2.6-4.7 5.5-4.700s5 1.7 5.5 4.7" />
    </>
  ),
  company: (
    <>
      <path d="M4 16.500v-12h7v12M11 8h5v8.500M2.5 16.500h15" />
      <path d="M6.5 7.500h2M6.5 10.500h2M6.5 13.500h2M13.5 11v0M13.5 13.500v0" />
    </>
  ),
  key: (
    <>
      <circle cx="7" cy="13" r="3.3" />
      <path d="m9.5 10.5 6.5-6.500M13 7l2.5 2.5" />
    </>
  ),
  role: (
    <>
      <rect x="3" y="4.5" width="14" height="11" rx="2" />
      <circle cx="7.3" cy="9" r="1.5" />
      <path d="M5 13c.3-1.2 1.1-1.7 2.3-1.700s2 .5 2.3 1.700M12 8.500h2.500M12 11.500h2.5" />
    </>
  ),
  command: <path d="m4 6 4 4-4 4M10 14.500h6" />,
  account: (
    <path d="M10 2.8 16.3 6.400v7.200L10 17.200l-6.3-3.600V6.400zM3.7 6.4 10 10l6.3-3.600M10 10v7.2" />
  ),
}

export type AwsMark = keyof typeof drawings

const kinds: Readonly<Record<AwsProfile["kind"], AwsMark>> = {
  console: "person",
  singleSignOn: "company",
  keys: "key",
  assumedRole: "role",
  process: "command",
  other: "key",
}

export const awsProfileMark = (kind: AwsProfile["kind"]): AwsMark =>
  Object.hasOwn(kinds, kind) ? kinds[kind] : "key"

export function AwsTileMark({ mark }: { mark: AwsMark }) {
  return (
    <span className="aws-tile-mark" data-mark={mark} aria-hidden="true">
      <svg
        viewBox="0 0 20 20"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {drawings[mark]}
      </svg>
    </span>
  )
}
