use super::{continuation::Continuation, AppliedUnits, ProviderIdentity, SessionChange};
use nessa_agent_domain::agent_execution::sessions::{ProviderContext, SessionId};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[test]
fn a_read_that_panics_before_the_applied_units_leaves_them_applied() {
    let mut state = Continuation::restore(None).unwrap();
    let mut applied = AppliedUnits::default();
    state
        .apply_kept(
            vec![SessionChange::Opened {
                id: SessionId::new("conversation").unwrap(),
                provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
                context: ProviderContext::Absent,
            }],
            &mut applied,
        )
        .unwrap();
    let read = catch_unwind(AssertUnwindSafe(|| {
        state.before_applied(&mut applied, |_| -> () { panic!("the reader failed") })
    }));
    assert!(read.is_err());
    assert_eq!(Continuation::applied_len(&applied), 1);
    assert!(state.snapshot.is_some());
    assert_eq!(
        state.before_applied(&mut applied, |before| before.snapshot.is_none()),
        Ok(true)
    );
    assert!(state.snapshot.is_some());
}
