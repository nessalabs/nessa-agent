import {
  refusalCode,
  refusalDetails,
  type ClientGroups,
  type TerminalsSetResumeSettingsParams,
  type TerminalResumeState,
} from "@nessa/client/internal"
import { RuleRefused, type RefusedPart } from "../model/terminal-resume"

export type TerminalResumeCalls = Pick<ClientGroups, "window">

/** Resume settings and kept programs, as Settings reads and changes them. */
export interface TerminalResumeGateway {
  read(): Promise<TerminalResumeState>
  /**
   * Keep `settings`; answers with what the gateway kept, and the kept
   * programs. Rejects with {@link RuleRefused} when the gateway refuses a rule.
   */
  set(settings: TerminalsSetResumeSettingsParams): Promise<TerminalResumeState>
  /** Forget one kept program; answers with what is kept now. */
  forget(terminalId: string): Promise<TerminalResumeState>
}

export function terminalResumeGateway({
  connected,
}: {
  connected: () => Promise<TerminalResumeCalls>
}): TerminalResumeGateway {
  return {
    read: async () => (await connected()).window.getTerminalResumeSettings(),
    set: async (settings) => {
      const { window: calls } = await connected()
      try {
        return await calls.setTerminalResumeSettings(settings)
      } catch (cause) {
        const part = refusedPart(cause)
        throw part ? new RuleRefused(part) : cause
      }
    },
    forget: async (terminalId) =>
      (await connected()).window.deleteSavedTerminal({ terminalId }),
  }
}

/** The part a gateway refusal names, when it is a refused rule. */
function refusedPart(cause: unknown): RefusedPart | undefined {
  const code = refusalCode(cause)
  if (code === "terminal_resume_rule_limit_reached") return "count"
  if (code !== "terminal_resume_rule_invalid") return undefined
  const details = refusalDetails(cause) as { field?: unknown } | null | undefined
  const field = details?.field
  return field === "program" || field === "folder" || field === "args" ? field : "program"
}
