import { NativeHooksRows } from "./native-hooks-rows"
import { PermissionRuleRows, TrustedAppRows } from "./permission-rule-rows"
import { ReviewNoticeRows } from "./review-notice-rows"
import { PermissionGrantRows } from "../../permissions/ui/permission-grant-rows"
import { Section } from "./settings-section"

export function PrivacyTab() {
  return (
    <>
      <Section id="access">
        <PermissionRuleRows />
        <TrustedAppRows />
        <ReviewNoticeRows />
        <PermissionGrantRows />
      </Section>
      <Section id="native-hooks">
        <NativeHooksRows />
      </Section>
    </>
  )
}
