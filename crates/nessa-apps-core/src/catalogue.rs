use crate::update::VersionTrust;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate<Id, Entry> {
    pub app: Id,
    pub digest: Id,
    pub trust: VersionTrust,
    pub entry: Entry,
}

pub fn offered<Id: Ord, Entry>(
    mut candidates: Vec<Candidate<Id, Entry>>,
    mut installed: Vec<Id>,
) -> Vec<Candidate<Id, Entry>> {
    candidates.sort_by(|left, right| {
        (&left.app, &left.digest, rank(left.trust)).cmp(&(
            &right.app,
            &right.digest,
            rank(right.trust),
        ))
    });
    candidates.dedup_by(|later, kept| later.app == kept.app && later.digest == kept.digest);
    installed.sort();
    candidates.retain(|candidate| {
        candidate.trust.installs_on_check() && installed.binary_search(&candidate.app).is_err()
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
    use super::{offered, Candidate};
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
            vec!["notes"],
        );
        assert_eq!(
            listed,
            vec![candidate("calendar", "cc", VersionTrust::MadeByNessa)]
        );
    }
}
