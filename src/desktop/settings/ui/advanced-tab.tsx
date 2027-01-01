import { useContext } from "react"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { OutsideApps } from "../../installed-apps/ui/outside-apps"
import { useSubagentsPreview } from "../../adapters/window-preferences"
import { Choice, Group, ItemRow, Row, Toggle } from "./settings-controls"
import { LaunchSourceRows } from "./launch-source-rows"
import {
  appFeatures,
  appPresets,
  changeFeatures,
  featureOn,
  presetFeatures,
  presetShown,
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
      <Group>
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
          {appFeatures
            .filter((feature) => !presetFeatures.includes(feature))
            .map((feature) => (
              <FeatureRow key={feature.id} feature={feature} settings={settings} />
            ))}
          <ItemRow
            label="Preset"
            detail="Turns the features below on or off together."
            data-feature-preset=""
            control={
              <Choice
                label="Preset"
                placeholder="Custom"
                value={presetShown(settings)}
                options={appPresets}
                onChange={(id) => changeFeatures({ kind: "preset", id })}
              />
            }
          />
          {presetFeatures.map((feature) => (
            <FeatureRow key={feature.id} feature={feature} settings={settings} />
          ))}
        </Group>
      ) : null}
    </>
  )
}

function FeatureRow({
  feature,
  settings,
}: {
  feature: AppFeature
  settings: ReturnType<typeof useFeatureSettings>
}) {
  return (
    <ItemRow
      label={feature.label}
      detail={feature.detail}
      data-feature={feature.id}
      control={
        <Toggle
          checked={featureOn(settings, feature.id)}
          onChange={(on) => changeFeatures({ kind: "feature", id: feature.id, on })}
        />
      }
    />
  )
}

function ExperimentalSection() {
  const [preview, setPreview] = useSubagentsPreview()
  return (
    <Group>
      <Row id="subagents-preview">
        <Toggle
          checked={preview === "on"}
          onChange={(on) => setPreview(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}
