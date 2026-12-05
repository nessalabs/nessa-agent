export const plan = { name: "leaderKill" }

export default async function leaderKillStep(run) {
  await run.killLeader()
}
