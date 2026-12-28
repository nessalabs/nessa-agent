import { version as appVersion } from "../../../../package.json"
import { Group, Row } from "./settings-controls"

export function AboutTab() {
  return (
    <>
      <p className="settings-about">
        <strong>nessa</strong> <span>Studio</span>
      </p>
      <Group>
        <Row id="version">
          <span className="settings-value">{appVersion}</span>
        </Row>
      </Group>
    </>
  )
}
