import { useContext } from "react"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { OutsideApps } from "../../installed-apps/ui/outside-apps"
import { useSubagentsPreview } from "../../adapters/window-preferences"
import { Group, ItemRow, Row, Toggle } from "./settings-controls"
import { LaunchSourceRows } from "./launch-source-rows"
import {
  appFeatures,
  changeFeatures,
  featureOn,
  useFeatureSettings,
  type AppFeature,
} from "../../app-mode"
import { Section } from "./settings-section"
import { SetupTab } from "./setup-tab"

export function AdvancedTab() {
  const { outsideKeys, requestId } = useContext(InstalledAppsContext)
  return (
    <>
      <Section id="mode">
        <ModeSection />
      </Section>
      <Section id="experimental">
        <ExperimentalSection />
      </Section>
      <Section id="mock-agents">
        <LaunchSourceRows />
      </Section>
      <Section id="outside-apps">
        <OutsideApps gateway={outsideKeys} requestId={requestId} />
      </Section>
      <Section id="setup">
        <SetupTab />
      </Section>
    </>
  )
}

function ModeSection() {
  const settings = useFeatureSettings()
  const advanced = settings.mode === "advanced"
  return (
    <>
      <Group title="Mode">
        <Row id="advanced-mode">
          <Toggle
            checked={advanced}
            onChange={(on) =>
              changeFeatures({ kind: "mode", mode: on ? "advanced" : "simple" })
            }
          />
        </Row>
      </Group>
      {advanced ? (
        <Group title="Features">
          {appFeatures.map((feature: AppFeature) => (
            <ItemRow
              key={feature.id}
              label={feature.label}
              detail={feature.detail}
              data-feature={feature.id}
              control={
                <Toggle
                  checked={featureOn(settings, feature.id)}
                  onChange={(on) =>
                    changeFeatures({ kind: "feature", id: feature.id, on })
                  }
                />
              }
            />
          ))}
        </Group>
      ) : null}
    </>
  )
}

function ExperimentalSection() {
  const [preview, setPreview] = useSubagentsPreview()
  return (
    <Group title="Experimental">
      <Row id="subagents-preview">
        <Toggle
          checked={preview === "on"}
          onChange={(on) => setPreview(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}
