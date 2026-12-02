import { explain, issueCall } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueOwners",
  default: 1,
  what: "times the person opens three issues (one a sub-issue) and finds each by its number, owner-wide in issue.list and by number in issue.read: numbers are counted per owner, which is stored as its kind and id",
  shuffled: 445,
}

/**
 * issueOwner: issues are keyed by their owner (organization, kind and id).
 * Three issues opened in a row get distinct numbers that only go up, other
 * steps' issues may land between them; each reads back by its number to the
 * same issue, and the owner-wide issue.list (no project) holds all three.
 */
export default async function issueOwnerStep(run, step, failures) {
  const title = `Owner numbers r${step.index} s${run.knobs.seed}`
  const opened = []
  try {
    for (const n of [1, 2, 3]) {
      const { issue } = await issueCall(run, "issue.create", {
        projectId: "default",
        title: `${title} ${n}`,
        ...(n === 2 ? { parent: opened[0].issueId } : {}),
      })
      opened.push(issue)
    }
  } catch (error) {
    failures.push(`issue.create was refused: ${explain(error)}`)
    return
  }
  const numbers = opened.map((each) => each.number)
  if (!numbers.every((number, n) => n === 0 || number > numbers[n - 1]))
    failures.push(`issue numbers did not go up per owner: ${JSON.stringify(numbers)}`)
  for (const issue of opened) {
    try {
      const read = await issueCall(run, "issue.read", { issue: String(issue.number) })
      if (read.issue.issueId !== issue.issueId)
        failures.push(
          `issue #${issue.number} reads back as ${read.issue.issueId}, not ${issue.issueId}`,
        )
    } catch (error) {
      failures.push(`issue #${issue.number} did not read back: ${explain(error)}`)
    }
  }
  const wanted = new Map(opened.map((each) => [each.issueId, each.number]))
  const found = new Map()
  let before
  for (let page = 0; page < 64 && found.size < wanted.size; page += 1) {
    const listed = await issueCall(run, "issue.list", {
      includeClosed: true,
      ...(before ? { before } : {}),
    })
    for (const card of listed.issues)
      if (wanted.has(card.issueId)) found.set(card.issueId, card.number)
    if (!listed.more) break
    before = listed.before
  }
  for (const [issueId, number] of wanted)
    if (found.get(issueId) !== number)
      failures.push(
        `the owner-wide issue.list shows ${issueId} as #${found.get(issueId)}, not #${number}`,
      )
}
