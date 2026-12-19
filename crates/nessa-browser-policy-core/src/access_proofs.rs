use crate::access::{AgentAccess, BrowserAccess};

#[kani::proof]
fn proof_agent_access_precedence_never_loosens() {
    let a: AgentAccess = kani::any();
    let b: AgentAccess = kani::any();
    let c: AgentAccess = kani::any();

    let combined = a.most_restrictive(b);

    // Restrictive combination never loosens either input.
    assert!(combined <= a);
    assert!(combined <= b);
    assert!(combined.rank() <= a.rank());
    assert!(combined.rank() <= b.rank());

    // Bounded meet-semilattice laws.
    assert_eq!(combined, b.most_restrictive(a));
    assert_eq!(a.most_restrictive(a), a);
    assert_eq!(
        a.most_restrictive(b).most_restrictive(c),
        a.most_restrictive(b.most_restrictive(c))
    );
    assert_eq!(a.most_restrictive(AgentAccess::Off), AgentAccess::Off);
    assert_eq!(a.most_restrictive(AgentAccess::On), a);

    kani::cover!(combined == AgentAccess::Off && a != AgentAccess::Off);
    kani::cover!(combined == AgentAccess::LocalGatewayOnly && a == AgentAccess::On);
    kani::cover!(combined == AgentAccess::On);
}

#[kani::proof]
fn proof_browser_access_precedence_never_loosens() {
    let a: BrowserAccess = kani::any();
    let b: BrowserAccess = kani::any();
    let c: BrowserAccess = kani::any();

    let combined = a.most_restrictive(b);

    // Restrictive combination never loosens either input.
    assert!(combined <= a);
    assert!(combined <= b);
    assert!(combined.rank() <= a.rank());
    assert!(combined.rank() <= b.rank());

    // Capability monotonicity: combining modes never grants browsing or downloads
    // that either operand forbade, and downloads always imply browsing.
    if combined.allows_browsing() {
        assert!(a.allows_browsing() && b.allows_browsing());
    }
    if combined.allows_downloads() {
        assert!(combined.allows_browsing());
        assert!(a.allows_downloads() && b.allows_downloads());
    }

    // Bounded meet-semilattice laws.
    assert_eq!(combined, b.most_restrictive(a));
    assert_eq!(a.most_restrictive(a), a);
    assert_eq!(
        a.most_restrictive(b).most_restrictive(c),
        a.most_restrictive(b.most_restrictive(c))
    );
    assert_eq!(a.most_restrictive(BrowserAccess::Off), BrowserAccess::Off);
    assert_eq!(a.most_restrictive(BrowserAccess::Full), a);

    kani::cover!(combined == BrowserAccess::Off && a != BrowserAccess::Off);
    kani::cover!(combined == BrowserAccess::ReadOnly && a == BrowserAccess::Full);
    kani::cover!(combined == BrowserAccess::Full);
}
