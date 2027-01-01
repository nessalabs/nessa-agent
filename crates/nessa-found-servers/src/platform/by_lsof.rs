use std::collections::BTreeSet;
use std::path::Path;

use super::lsof::{listeners, places};
use crate::mine::{below, Program, Seen};

pub(super) trait System {
    fn lsof(&self, arguments: &[&str]) -> Option<Vec<u8>>;

    fn session(&self, process: u32) -> Option<u32>;
}

pub(super) fn seen_by(system: &impl System, folder: &Path) -> Option<Seen> {
    let heard =
        listeners(&system.lsof(&["-w", "-nP", "+c", "0", "-iTCP", "-sTCP:LISTEN", "-FpgRctn"])?);
    if heard.programs.is_empty() {
        return Some(Seen::default());
    }
    let leaders = heard.programs.values().map(|program| program.group);
    let wanted: BTreeSet<_> = heard.programs.keys().copied().chain(leaders).collect();
    let wanted: Vec<_> = wanted.iter().map(u32::to_string).collect();
    let wanted = wanted.join(",");
    let places = places(&system.lsof(&["-w", "-nP", "-a", "-d", "cwd", "-p", &wanted, "-FpRn"])?);
    let mut seen = Seen {
        sockets: heard.sockets,
        ..Seen::default()
    };
    for (process, program) in heard.programs {
        let works_in = places.get(&process).and_then(|at| at.works_in.as_deref());
        let Some(below) = works_in.and_then(|works_in| below(folder, works_in)) else {
            continue;
        };
        let Some(session) = system.session(process) else {
            continue;
        };
        if let Some(leader) = places.get(&program.group) {
            let parent = leader.parent;
            seen.parents_of_leaders.insert(program.group, parent);
        }
        let program = Program {
            parent: program.parent,
            group: program.group,
            session,
            name: program.name,
            below,
        };
        seen.programs.insert(process, program);
    }
    Some(seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::found;
    use nessa_found_servers_talk::Answer;

    const LISTENING: &[u8] = b"p477\ng470\nR1\ncnode\nf23\ntIPv6\nn*:3000\np512\ng512\nR9\ncagent\nf3\ntIPv4\nn*:8080\np600\ng600\nR1\ncelsewhere\nf3\ntIPv4\nn*:9000\np601\ng601\nR1\ncgone\nf3\ntIPv4\nn*:9001\n";
    const PLACES: &[u8] = b"p470\nR1\nfcwd\nn/\np477\nR1\nfcwd\nn/shop/web\np512\nR9\nfcwd\nn/shop\np600\nR1\nfcwd\nn/shopping\np601\nR1\nfcwd\nn/shop\n";

    struct Recorded {
        listening: Option<&'static [u8]>,
        places: Option<&'static [u8]>,
    }

    impl System for Recorded {
        fn lsof(&self, arguments: &[&str]) -> Option<Vec<u8>> {
            let Some(at) = arguments.iter().position(|one| *one == "-p") else {
                return self.listening.map(<[u8]>::to_vec);
            };
            assert_eq!(arguments[at + 1], "470,477,512,600,601");
            self.places.map(<[u8]>::to_vec)
        }

        fn session(&self, process: u32) -> Option<u32> {
            (process != 601).then_some(process)
        }
    }

    #[test]
    fn spec_foundserver_001_a_whole_look_on_macos() {
        let recorded = Recorded {
            listening: Some(LISTENING),
            places: Some(PLACES),
        };
        let seen = seen_by(&recorded, Path::new("/shop")).unwrap();
        let Answer::Found { listeners, .. } = found(seen, 9) else {
            panic!("it looked");
        };
        let told: Vec<_> = listeners
            .iter()
            .map(|one| (one.port, one.program.as_str(), one.folder.as_str()))
            .collect();
        assert_eq!(told, [(3000, "node", "web")]);
    }

    #[test]
    fn spec_foundserver_004_lsof_that_fails_is_no_empty_look() {
        for listening in [None, Some(LISTENING)] {
            let places = None;
            assert!(seen_by(&Recorded { listening, places }, Path::new("/shop")).is_none());
        }
        let nothing = Recorded {
            listening: Some(b""),
            places: None,
        };
        let seen = seen_by(&nothing, Path::new("/shop")).unwrap();
        assert!(seen.programs.is_empty());
    }
}
