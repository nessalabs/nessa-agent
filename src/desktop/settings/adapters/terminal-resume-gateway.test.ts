import { answeringClient, losing, refusing } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { RuleRefused } from "../model/terminal-resume"
import { terminalResumeGateway } from "./terminal-resume-gateway"

const settings = { enabled: true, rules: [{ program: "x", action: "allow" as const }] }

function setting(cause: Error) {
  const { calls } = answeringClient({
    "terminals.setResumeSettings": () => {
      throw cause
    },
  })
  return terminalResumeGateway({ connected: async () => calls }).set(settings)
}

it("names the part of a rule the gateway refused", async () => {
  const refused = (details?: unknown) =>
    refusing("terminal_resume_rule_invalid", { details })
  await expect(setting(refused({ field: "folder" }))).rejects.toEqual(
    new RuleRefused("folder"),
  )
  await expect(setting(refused())).rejects.toEqual(new RuleRefused("program"))
  await expect(setting(refusing("terminal_resume_rule_limit_reached"))).rejects.toEqual(
    new RuleRefused("count"),
  )
})

it("passes any other failure on as it came", async () => {
  await expect(setting(losing())).rejects.not.toBeInstanceOf(RuleRefused)
  await expect(setting(refusing("not_allowed"))).rejects.toMatchObject({
    code: "not_allowed",
  })
})
