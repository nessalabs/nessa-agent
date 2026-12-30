const IMAGE: &str = "bsh_KC74wkwmxzdt57Y9MxwBdSJlBa75Lfjz0BvFC-6SuS4";
pub fn boat_image() -> Option<&'static str> {
    Some(IMAGE)
}

const RETIRED_AGENT37_THREAD_TEMPLATE: &str = "nessa-runtime@1";

/// Returns the pinned Agent37 Cloud Box template carrying `nessa-gateway-bootstrap`,
/// or `None` until the Agent37 cloud build publishes one (#1352).
pub fn agent37_cloud_box_template() -> Option<&'static str> {
    None
}

pub fn agent37_template() -> Option<&'static str> {
    agent37_cloud_box_template()
}

pub fn validated_agent37_cloud_box_template(candidate: Option<&str>) -> Option<&str> {
    let template = candidate?.trim();
    if template.is_empty()
        || template == RETIRED_AGENT37_THREAD_TEMPLATE
        || template
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return None;
    }
    Some(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent37_cloud_box_template_fails_closed_until_bootstrap_template_is_pinned() {
        assert_eq!(agent37_cloud_box_template(), None);
        assert_eq!(agent37_template(), None);
    }

    #[test]
    fn validated_agent37_cloud_box_template_rejects_retired_and_malformed_values() {
        assert_eq!(validated_agent37_cloud_box_template(None), None);
        assert_eq!(validated_agent37_cloud_box_template(Some("")), None);
        assert_eq!(validated_agent37_cloud_box_template(Some("   ")), None);
        assert_eq!(
            validated_agent37_cloud_box_template(Some("nessa-runtime@1")),
            None
        );
        assert_eq!(
            validated_agent37_cloud_box_template(Some("nessa cloud box@1")),
            None
        );
        assert_eq!(
            validated_agent37_cloud_box_template(Some("nessa-cloud-box@1")),
            Some("nessa-cloud-box@1")
        );
    }
}
