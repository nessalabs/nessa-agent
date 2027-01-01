use nessa_found_servers_talk::{
    Answer, Listening, MAX_FOLDER_CHARS, MAX_PROGRAM_CHARS, MOST_LISTENERS,
};
use nessa_types::hidden_text::hidden_character;
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
#[cfg(any(unix, test))]
use std::path::Path;

const NO_NAME: &str = "unnamed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Program {
    pub(crate) parent: u32,
    pub(crate) group: u32,
    pub(crate) session: u32,
    pub(crate) name: String,
    pub(crate) below: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Socket {
    pub(crate) port: u16,
    pub(crate) process: u32,
    pub(crate) address: IpAddr,
}

#[derive(Debug, Default)]
pub(crate) struct Seen {
    pub(crate) programs: BTreeMap<u32, Program>,
    pub(crate) parents_of_leaders: HashMap<u32, u32>,
    pub(crate) sockets: Vec<Socket>,
}

#[cfg(any(unix, test))]
pub(crate) fn below(folder: &Path, works_in: &Path) -> Option<String> {
    let below = works_in.strip_prefix(folder).ok()?;
    Some(below.to_string_lossy().into_owned())
}

pub(crate) fn found(seen: Seen, nessa: u32) -> Answer {
    let is_nessas = |process: u32, program: &Program| {
        let leads = seen.parents_of_leaders.get(&program.group);
        process == nessa || program.parent == nessa || leads == Some(&nessa)
    };
    let mut sockets = seen.sockets;
    sockets.sort_unstable();
    sockets.dedup();
    let mut listeners: Vec<_> = sockets
        .into_iter()
        .filter_map(|socket| Some((socket, seen.programs.get(&socket.process)?)))
        .filter(|(socket, program)| !is_nessas(socket.process, program))
        .map(|(socket, program)| listening(socket, program))
        .take(MOST_LISTENERS + 1)
        .collect();
    let more = listeners.len() > MOST_LISTENERS;
    listeners.truncate(MOST_LISTENERS);
    Answer::Found { listeners, more }
}

fn listening(socket: Socket, program: &Program) -> Listening {
    Listening {
        process: socket.process,
        session: program.session,
        program: name(&program.name),
        folder: end_of(&shown(&program.below)),
        address: socket.address,
        port: socket.port,
    }
}

fn shown(text: &str) -> String {
    text.chars().filter(|one| !hidden_character(*one)).collect()
}

fn name(text: &str) -> String {
    let name = shown(text);
    let name: String = name.trim().chars().take(MAX_PROGRAM_CHARS).collect();
    match name.is_empty() {
        true => NO_NAME.to_owned(),
        false => name,
    }
}

fn end_of(folder: &str) -> String {
    let long = folder.chars().count();
    if long <= MAX_FOLDER_CHARS {
        return folder.to_owned();
    }
    let end = folder.chars().skip(long - MAX_FOLDER_CHARS + 1);
    std::iter::once('…').chain(end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    const NESSA: u32 = 10;

    fn program(parent: u32, group: u32) -> Program {
        Program {
            parent,
            group,
            session: group,
            name: "node".into(),
            below: String::new(),
        }
    }

    fn seen(programs: impl IntoIterator<Item = (u32, Program)>) -> Seen {
        let programs: BTreeMap<_, _> = programs.into_iter().collect();
        let sockets = programs.keys().map(|process| Socket {
            port: 3000 + *process as u16,
            process: *process,
            address: Ipv4Addr::LOCALHOST.into(),
        });
        Seen {
            sockets: sockets.collect(),
            programs,
            parents_of_leaders: HashMap::new(),
        }
    }

    fn told(seen: Seen) -> (Vec<Listening>, bool) {
        match found(seen, NESSA) {
            Answer::Found { listeners, more } => (listeners, more),
            Answer::CouldNotLook => panic!("it looked"),
        }
    }

    fn processes(seen: Seen) -> Vec<u32> {
        told(seen).0.iter().map(|one| one.process).collect()
    }

    #[test]
    fn spec_foundserver_002_what_nessa_runs_is_left_out() {
        let mut all = seen([
            (NESSA, program(1, 1)),
            (20, program(NESSA, 20)),
            (21, program(20, 20)),
            (22, program(1, 20)),
            (30, program(20, 30)),
            (40, program(1, 40)),
        ]);
        all.parents_of_leaders = [(1, 0), (20, NESSA), (30, 20), (40, 1)].into();
        assert_eq!(processes(all), [30, 40]);
    }

    #[test]
    fn spec_foundserver_001_odd_names() {
        let odd = |name: &str, below: &str| {
            let mut odd = program(1, 1);
            (odd.name, odd.below) = (name.into(), below.into());
            let one = told(seen([(5, odd)])).0.remove(0);
            (one.program, one.folder)
        };
        assert_eq!(
            odd("a\u{202e}b\n", "x\u{1b}[31m y"),
            ("ab".into(), "x[31m y".into())
        );
        assert_eq!(odd("\u{200b} ", ""), (NO_NAME.into(), String::new()));
        let (name, folder) = odd(&"é".repeat(300), &format!("{}/end", "é".repeat(300)));
        assert_eq!(name.chars().count(), MAX_PROGRAM_CHARS);
        assert_eq!(folder.chars().count(), MAX_FOLDER_CHARS);
        assert!(folder.starts_with('…') && folder.ends_with("é/end"));
    }

    #[test]
    fn spec_foundserver_001_next_to_it_left_out() {
        let below = |at: &str| below(Path::new("/work/shop"), Path::new(at));
        assert_eq!(below("/work/shop"), Some(String::new()));
        assert_eq!(below("/work/shop/apps/web"), Some("apps/web".into()));
        assert_eq!(below("/work/shop-two"), None);
        assert_eq!(below("/work"), None);
    }

    #[test]
    fn spec_foundserver_003_no_more_than_the_answer_holds() {
        let many = |count: u32| seen((100..100 + count).map(|one| (one, program(1, 1))));
        let most = MOST_LISTENERS as u32;
        let (listeners, more) = told(many(most));
        assert_eq!((listeners.len(), more), (MOST_LISTENERS, false));
        let (listeners, more) = told(many(most + 1));
        assert_eq!((listeners.len(), more), (MOST_LISTENERS, true));
        assert_eq!(listeners[0].process, 100);
    }

    #[test]
    fn the_largest_answer_fits() {
        let mut widest = program(1, 1);
        widest.name = "\u{10ffff}".repeat(MAX_PROGRAM_CHARS);
        widest.below = "\u{10ffff}".repeat(MAX_FOLDER_CHARS);
        let most = MOST_LISTENERS as u32;
        let mut all = seen((60_000..60_000 + most).map(|one| (one, widest.clone())));
        let wide = "1111:2222:3333:4444:5555:6666:7777:8888";
        for socket in &mut all.sockets {
            (socket.port, socket.address) = (65_535, wide.parse().unwrap());
        }
        let text = serde_json::to_vec(&found(all, NESSA)).unwrap();
        assert!(text.len() < nessa_found_servers_talk::MAX_ANSWER_BYTES);
    }
}
