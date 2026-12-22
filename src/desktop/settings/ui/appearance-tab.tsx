import { useIconFamilyPreference } from "../../adapters/icon-family-preference"
import { useTintFromPicture } from "../../adapters/header-image"
import { useThemePreference } from "../../adapters/theme-preference"
import { useSwitchSurface } from "../../ui/surface-switch"
import { iconFamilies } from "../../model/icon-family"
import { desktopThemes } from "../../model/theme"
import { useMotionPreference } from "../../adapters/motion-preference"
import {
  useDriftPreference,
  useGreetingPreference,
  useNewTabRecentsPreference,
  usePictureInConversationsPreference,
} from "../../adapters/window-preferences"
import { motionChoices } from "../../model/motion"
import {
  DesktopIcon,
  DesktopIconProvider,
  iconFamilyDrawings,
  type DesktopIconRole,
} from "../../ui/icons"
import { Choices, Group, Row, Segmented, SettingGroup, Toggle } from "./settings-controls"
import { Section } from "./settings-section"
import { ChoiceCheck } from "./choice-check"

export function AppearanceTab() {
  return (
    <>
      <Section id="theme">
        <ThemeSection />
      </Section>
      <Section id="header">
        <HeaderSection />
      </Section>
      <Section id="motion">
        <MotionSection />
      </Section>
      <Section id="new-tab">
        <NewTabSection />
      </Section>
    </>
  )
}

const iconPreview: readonly DesktopIconRole[] = [
  "sidebar",
  "search",
  "newSession",
  "thinking",
  "send",
]

function ThemeSection() {
  const [theme, setTheme] = useThemePreference()
  const [family, setFamily] = useIconFamilyPreference()
  const switchSurface = useSwitchSurface()
  return (
    <>
      <SettingGroup id="theme-colour">
        <Choices
          options={desktopThemes}
          value={theme}
          onChange={(next) => void switchSurface(() => setTheme(next))}
          art={(id) => (
            <span
              className="settings-choice-art settings-theme-preview"
              data-desktop-theme={id}
              aria-hidden="true"
            >
              <span className="settings-theme-side" />
              <span className="settings-theme-main">
                <i />
                <i />
                <b />
              </span>
              <ChoiceCheck />
            </span>
          )}
        />
      </SettingGroup>
      <SettingGroup id="icon-family">
        <Choices
          options={iconFamilies}
          value={family}
          onChange={setFamily}
          art={(id) => (
            <DesktopIconProvider icons={iconFamilyDrawings[id]}>
              <span
                className="settings-choice-art settings-icon-preview"
                aria-hidden="true"
              >
                {iconPreview.map((role) => (
                  <DesktopIcon key={role} name={role} />
                ))}
                <ChoiceCheck />
              </span>
            </DesktopIconProvider>
          )}
        />
      </SettingGroup>
    </>
  )
}

function HeaderSection() {
  const [tint, setTint] = useTintFromPicture()
  const [greeting, setGreeting] = useGreetingPreference()
  const [inConversations, setInConversations] = usePictureInConversationsPreference()
  return (
    <Group title="Header picture" note="Change the picture from Customize on Home.">
      <Row id="tint-from-picture">
        <Toggle checked={tint} onChange={setTint} />
      </Row>
      <Row id="picture-in-conversations">
        <Toggle
          checked={inConversations === "on"}
          onChange={(on) => setInConversations(on ? "on" : "off")}
        />
      </Row>
      <Row id="show-greeting">
        <Toggle
          checked={greeting === "on"}
          onChange={(on) => setGreeting(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function NewTabSection() {
  const [recents, setRecents] = useNewTabRecentsPreference()
  return (
    <Group title="New tab">
      <Row id="new-tab-recents">
        <Toggle
          checked={recents === "on"}
          onChange={(on) => setRecents(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function MotionSection() {
  const [motion, setMotion] = useMotionPreference()
  const [drift, setDrift] = useDriftPreference()
  return (
    <Group title="Motion" note="System follows your OS Reduce motion setting.">
      <Row id="animations">
        <Segmented value={motion} onChange={setMotion} options={motionChoices} />
      </Row>
      <Row id="drifting-light">
        <Toggle checked={drift === "on"} onChange={(on) => setDrift(on ? "on" : "off")} />
      </Row>
    </Group>
  )
}
