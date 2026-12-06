export function judge(attempts, last, killed) {
  const found = []
  const commits = attempts
    .filter((each) => each.answer === "committed")
    .sort((a, b) => a.revision - b.revision)
  let gaps = 0
  let at = 0
  for (const commit of commits) {
    if (commit.revision === at) found.push(`revision ${at} was committed twice`)
    else if (commit.revision === at + 2) gaps += 1
    else if (commit.revision !== at + 1)
      found.push(`revision ${commit.revision} follows ${at}`)
    if ((commit.expected ?? 0) !== commit.revision - 1)
      found.push(
        `revision ${commit.revision} was committed over an expected ${commit.expected}`,
      )
    at = commit.revision
  }
  if (gaps > killed)
    found.push(`${gaps} revisions have no writer, with ${killed} writers killed`)
  const organization = commits[0]?.organization
  let epoch = 0
  let gone = false
  for (const commit of commits) {
    if (gone) found.push(`revision ${commit.revision} was committed after gone`)
    if (commit.organization !== organization)
      found.push(`revision ${commit.revision} moved to ${commit.organization}`)
    if (commit.epoch < epoch)
      found.push(`revision ${commit.revision} lowered the epoch to ${commit.epoch}`)
    epoch = commit.epoch
    gone = commit.state === "gone"
  }
  const whole = gaps === 0
  const everGone = commits.some((each) => each.state === "gone")
  for (const attempt of attempts) {
    if (attempt.answer === "terminal" && whole && !everGone)
      found.push("a put was refused terminal with no gone row")
    if (attempt.answer === "organization" && attempt.organization === organization)
      found.push("a put of the row's own organization was refused organization")
  }
  const tail = commits.at(-1)
  if (!last || !tail) found.push("no row was committed")
  else if (last.revision === tail.revision) {
    for (const key of ["organization", "state", "epoch"])
      if (last[key] !== tail[key])
        found.push(`the row's ${key} is ${last[key]}, the last commit wrote ${tail[key]}`)
  } else if (!(last.revision === tail.revision + 1 && gaps < killed))
    found.push(
      `the row is at revision ${last.revision}, the last commit at ${tail.revision}`,
    )
  return found
}
