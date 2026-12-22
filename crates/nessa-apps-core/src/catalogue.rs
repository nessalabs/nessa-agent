use crate::update::VersionTrust;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate<Id, Entry> {
    pub app: Id,
    pub digest: Id,
    pub trust: VersionTrust,
    pub entry: Entry,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Held<Id> {
    pub app: Id,
    pub digest: Id,
    pub trust: VersionTrust,
    pub live: bool,
}

pub fn updates<Id: PartialEq, Entry>(held: &Held<Id>, candidate: &Candidate<Id, Entry>) -> bool {
    held.app == candidate.app
        && held.live
        && held.trust == VersionTrust::MadeByNessa
        && candidate.trust == VersionTrust::MadeByNessa
        && held.digest != candidate.digest
}

pub fn offered<Id: Ord, Entry>(
    mut candidates: Vec<Candidate<Id, Entry>>,
    mut installed: Vec<Held<Id>>,
) -> Vec<Candidate<Id, Entry>> {
    candidates.sort_by(|left, right| {
        (&left.app, &left.digest, rank(left.trust)).cmp(&(
            &right.app,
            &right.digest,
            rank(right.trust),
        ))
    });
    candidates.dedup_by(|later, kept| later.app == kept.app && later.digest == kept.digest);
    installed.sort_by(|left, right| left.app.cmp(&right.app));
    candidates.retain(|candidate| {
        candidate.trust.installs_on_check()
            && installed
                .binary_search_by(|held| held.app.cmp(&candidate.app))
                .map_or(true, |at| updates(&installed[at], candidate))
    });
    candidates
}

fn rank(trust: VersionTrust) -> u8 {
    match trust {
        VersionTrust::Blocked => 0,
        VersionTrust::MadeByNessa => 1,
        VersionTrust::ApprovedByTeam => 2,
        VersionTrust::Local => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::{offered, Candidate, Held};
    use crate::update::VersionTrust;

    fn candidate(
        app: &'static str,
        digest: &'static str,
        trust: VersionTrust,
    ) -> Candidate<&'static str, ()> {
        Candidate {
            app,
            digest,
            trust,
            entry: (),
        }
    }

    fn held(app: &'static str, digest: &'static str, trust: VersionTrust) -> Held<&'static str> {
        Held {
            app,
            digest,
            trust,
            live: true,
        }
    }

    #[test]
    fn spec_plugin_020_only_a_live_app_nessa_made_is_offered_the_version_nessa_ships() {
        let shipped = candidate("student", "bb", VersionTrust::MadeByNessa);
        let offers = |installed: Held<&'static str>| {
            offered(
                vec![
                    shipped.clone(),
                    candidate("student", "cc", VersionTrust::ApprovedByTeam),
                ],
                vec![held("another", "bb", VersionTrust::MadeByNessa), installed],
            )
        };
        assert_eq!(
            offers(held("student", "aa", VersionTrust::MadeByNessa)),
            vec![shipped.clone()]
        );
        for kept in [
            held("student", "bb", VersionTrust::MadeByNessa),
            held("student", "aa", VersionTrust::ApprovedByTeam),
            held("student", "aa", VersionTrust::Local),
            Held {
                live: false,
                ..held("student", "aa", VersionTrust::MadeByNessa)
            },
        ] {
            assert_eq!(offers(kept.clone()), Vec::new(), "{kept:?}");
        }
    }

    #[test]
    fn spec_plugin_018_catalogue_lists_each_version_once_as_nessa_first() {
        let listed = offered(
            vec![
                candidate("notes", "bb", VersionTrust::ApprovedByTeam),
                candidate("student", "aa", VersionTrust::ApprovedByTeam),
                candidate("student", "aa", VersionTrust::MadeByNessa),
                candidate("calendar", "cc", VersionTrust::ApprovedByTeam),
            ],
            Vec::new(),
        );
        assert_eq!(
            listed,
            vec![
                candidate("calendar", "cc", VersionTrust::ApprovedByTeam),
                candidate("notes", "bb", VersionTrust::ApprovedByTeam),
                candidate("student", "aa", VersionTrust::MadeByNessa),
            ]
        );
    }

    #[test]
    fn spec_plugin_018_catalogue_leaves_out_installed_blocked_and_local() {
        let listed = offered(
            vec![
                candidate("notes", "bb", VersionTrust::ApprovedByTeam),
                candidate("notes", "dd", VersionTrust::ApprovedByTeam),
                candidate("blocked", "ee", VersionTrust::Blocked),
                candidate("blocked", "ee", VersionTrust::MadeByNessa),
                candidate("local", "ff", VersionTrust::Local),
                candidate("calendar", "cc", VersionTrust::MadeByNessa),
            ],
            vec![held("notes", "aa", VersionTrust::ApprovedByTeam)],
        );
        assert_eq!(
            listed,
            vec![candidate("calendar", "cc", VersionTrust::MadeByNessa)]
        );
    }
}
