import { realTimer } from "../src/time.ts"
import { startOutside, type OutsidePlan } from "./world.ts"

const plan = JSON.parse(process.argv[2] ?? "null") as OutsidePlan | null
if (plan === null) throw new Error("say what to run as one JSON argument")

const outside = await startOutside(plan, realTimer().wallNow)
process.stdout.write("The stand-ins are ready\n")

const end = () => {
  void outside.close().then(() => process.exit(0))
}
process.once("SIGTERM", end)
process.once("SIGINT", end)
