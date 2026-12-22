import type { DecisionInsightsSource } from "../../workspace"
import type { HelperSettings } from "../../workspace/model/decision-insights"

export type EasyChoiceSettings = Pick<
  HelperSettings,
  "easyChoices" | "easyAfterSeconds" | "screen"
> & { readonly rev: number }

export interface DecisionSettingsGateway {
  read(projectId?: string): Promise<EasyChoiceSettings>
  set(settings: EasyChoiceSettings): Promise<EasyChoiceSettings>
}

function easyOf(settings: HelperSettings, rev: number): EasyChoiceSettings {
  return {
    easyChoices: settings.easyChoices,
    easyAfterSeconds: settings.easyAfterSeconds,
    screen: settings.screen,
    rev,
  }
}

export function decisionSettingsGateway(
  source: Pick<DecisionInsightsSource, "helper" | "setHelper">,
): DecisionSettingsGateway {
  return {
    read: async (projectId) => {
      const kept = await source.helper(projectId ?? null)
      return easyOf(kept.own ?? kept.defaults, kept.rev)
    },
    set: async ({ rev, easyChoices, easyAfterSeconds }) => {
      const saved = await source.setHelper(
        null,
        { kind: "setEasyChoices", easyChoices, easyAfterSeconds },
        rev,
      )
      if (saved.status !== "done")
        throw new Error(`The easy choices were not saved: ${saved.status}`)
      return easyOf(saved.helper.defaults, saved.helper.rev)
    },
  }
}
