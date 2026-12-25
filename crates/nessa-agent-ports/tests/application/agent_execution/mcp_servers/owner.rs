//! A grant and the sessions registered under it, with no client: what
//! revoking ends, and what is refused after (MCPPORT-008).
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A session that counts how often its grant ended it.
#[derive(Default)]
struct Counted(AtomicUsize);
impl Counted {
    fn ended(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}
impl GrantedSession for Counted {
    fn grant_revoked(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A session that registers another under its own grant as it ends.
struct Reentrant {
    owner: McpOwner,
    refused: Mutex<Option<McpError>>,
}
impl GrantedSession for Reentrant {
    fn grant_revoked(self: Arc<Self>) {
        let again = self.owner.admit(|| Arc::new(Counted::default()));
        *self.refused.lock().unwrap() = again.err();
    }
}

fn owner() -> McpOwner {
    McpOwner::new(SessionId::new("conversation").unwrap())
}

fn admitted(owner: &McpOwner) -> Arc<Counted> {
    owner.admit(|| Arc::new(Counted::default())).unwrap()
}

#[test]
fn revoking_ends_each_session_of_the_grant_once_and_no_others() {
    let (own, other) = (owner(), owner());
    let sessions = [admitted(&own), admitted(&own.clone())];
    let apart = admitted(&other);
    own.revoke();
    own.clone().revoke();
    assert_eq!(sessions.each_ref().map(|each| each.ended()), [1, 1]);
    assert_eq!(apart.ended(), 0);
    assert!(own.revoked() && !other.revoked());
}

#[test]
fn spec_mcpport_008_revoked_before_registering() {
    let owner = owner();
    owner.revoke();
    let made = owner.admit(|| -> Arc<Counted> { panic!("a session was made") });
    assert!(matches!(made, Err(McpError::Closed)));
    let checked = owner.while_granted(|| -> Result<(), McpError> { panic!("the check ran") });
    assert!(matches!(checked, Err(McpError::Closed)));
}

#[test]
fn a_session_may_use_its_grant_as_it_is_ended() {
    let owner = owner();
    let session = owner
        .admit(|| {
            Arc::new(Reentrant {
                owner: owner.clone(),
                refused: Mutex::default(),
            })
        })
        .unwrap();
    owner.revoke();
    let refused = session.refused.lock().unwrap().take();
    assert!(matches!(refused, Some(McpError::Closed)));
}

#[test]
fn a_dropped_session_is_not_kept() {
    let owner = owner();
    for _ in 0..100 {
        drop(admitted(&owner));
    }
    let open = admitted(&owner);
    assert_eq!(owner.held(), 1);
    owner.revoke();
    assert_eq!((owner.held(), open.ended()), (0, 1));
}

/// A session either is there for the revocation to end or is refused, however
/// the two meet.
#[test]
fn registering_while_the_grant_is_revoked_leaves_no_session_open() {
    for _ in 0..200 {
        let owner = owner();
        let meet = std::sync::Barrier::new(3);
        let opened = std::thread::scope(|scope| {
            let openers = [(); 2].map(|()| {
                scope.spawn(|| {
                    meet.wait();
                    owner.admit(|| Arc::new(Counted::default()))
                })
            });
            meet.wait();
            owner.revoke();
            openers.map(|opener| opener.join().unwrap())
        });
        for session in opened {
            match session {
                Ok(session) => assert_eq!(session.ended(), 1),
                Err(error) => assert!(matches!(error, McpError::Closed)),
            }
        }
    }
}
