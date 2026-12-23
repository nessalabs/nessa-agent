use crate::{
    binding::AcpBinding,
    vendors::{claude::Claude, codex::Codex, BUNDLED_CONTEXT_TOKENS, BUNDLED_OUTPUT_TOKENS},
};
use nessa_agent_domain::common::value_objects::TokenLimits;

fn limits() -> TokenLimits {
    TokenLimits::new(BUNDLED_CONTEXT_TOKENS, BUNDLED_OUTPUT_TOKENS).unwrap()
}

#[test]
fn spec_embed_016_an_agent_says_what_a_program_of_its_own_needs() {
    type Binding = AcpBinding<Claude>;
    assert!(Binding::default_model().is_some_and(|id| Binding::model_named(id, limits()).is_ok()));
    assert_eq!(Binding::settings_variables(), ["CLAUDE_CONFIG_DIR"]);
    let held: Vec<_> = Binding::credential_variables().collect();
    assert_eq!(held, ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"]);
}

#[test]
fn spec_embed_016_a_model_known_by_name_can_be_bound() {
    let model = AcpBinding::<Claude>::model_named("claude-next", limits()).unwrap();
    let limits = limits();
    assert!(AcpBinding::<Claude>::validate_policy(&model, limits, true, false).is_ok());
    assert!(AcpBinding::<Codex>::validate_policy(&model, limits, true, false).is_err());
    for wrong in ["", "claude next", "claude\n"] {
        assert!(
            AcpBinding::<Claude>::model_named(wrong, limits).is_err(),
            "{wrong:?}"
        );
    }
}
