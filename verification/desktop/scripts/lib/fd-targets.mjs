const closedMidWalk = /^find: .\/proc\/[0-9]+\/fd\/[0-9]+.: No such file or directory$/

export const findFdTargets = (fds) => [
  "find",
  fds,
  "-ignore_readdir_race",
  "-mindepth",
  "1",
  "-printf",
  "%l\n",
]

export function fdTargetsFrom(listed) {
  const errors = listed.stderr.split("\n").filter(Boolean)
  const raced =
    listed.status === 1 &&
    errors.length > 0 &&
    errors.every((line) => closedMidWalk.test(line))
  if (listed.status !== 0 && !raced) return { error: listed.stderr.trim() }
  return { targets: listed.stdout.split("\n").filter(Boolean) }
}
