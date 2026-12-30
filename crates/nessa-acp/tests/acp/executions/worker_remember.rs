use super::{accepted_remember, PermissionContext};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::{PermissionEffect, PermissionOptionId};
use nessa_agent_ports::agent_execution::agents::AgentError;

fn context(once_allow: bool, once_deny: bool) -> PermissionContext {
    PermissionContext {
        execution: ExecutionId::new("turn").unwrap(),
        tool: "Read".into(),
        once_allow: once_allow.then(|| PermissionOptionId::new("allow-once").unwrap()),
        once_deny: once_deny.then(|| PermissionOptionId::new("deny-once").unwrap()),
        specific: true,
        awaiting_consult: false,
        mcp: None,
    }
}

#[test]
fn a_remember_choice_needs_the_once_option_of_its_own_execution() {
    let review = context(true, false);
    let execution = ExecutionId::new("turn").unwrap();
    assert_eq!(
        accepted_remember(&review, &execution, PermissionEffect::Allow)
            .unwrap()
            .as_str(),
        "allow-once"
    );
    assert!(matches!(
        accepted_remember(&review, &execution, PermissionEffect::Deny),
        Err(AgentError::InvalidInput(text)) if text.contains("no once choice")
    ));
    let other = ExecutionId::new("other").unwrap();
    assert!(matches!(
        accepted_remember(&review, &other, PermissionEffect::Allow),
        Err(AgentError::InvalidInput(text)) if text.contains("different execution")
    ));
    let unoffered = context(false, false);
    assert!(matches!(
        accepted_remember(&unoffered, &execution, PermissionEffect::Allow),
        Err(AgentError::InvalidInput(text)) if text.contains("no once choice")
    ));
}
