use crate::mine::{below, Program, Seen, Socket};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

const LISTENS: &str = "0A";
const DELETED: &str = " (deleted)";

pub(super) trait System {
    fn read(&self, file: &str) -> Option<Vec<u8>>;

    fn names(&self, folder: &str) -> Option<Vec<String>>;

    fn link(&self, file: &str) -> Option<PathBuf>;
}

struct Stat {
    name: String,
    parent: u32,
    group: u32,
    session: u32,
}

pub(super) fn seen_by(system: &impl System, folder: &Path) -> Option<Seen> {
    let listening = listening(system)?;
    let mut seen = Seen::default();
    for process in processes(system)? {
        let Some(below) = works_in(system, process).and_then(|at| below(folder, &at)) else {
            continue;
        };
        let sockets = sockets(system, process, &listening);
        if sockets.is_empty() {
            continue;
        }
        let Some(stat) = stat(system, process) else {
            continue;
        };
        if let Some(leader) = self::stat(system, stat.group) {
            seen.parents_of_leaders.insert(stat.group, leader.parent);
        }
        let program = Program {
            parent: stat.parent,
            group: stat.group,
            session: stat.session,
            name: program_file(system, process).unwrap_or(stat.name),
            below,
        };
        seen.programs.insert(process, program);
        seen.sockets.extend(sockets);
    }
    Some(seen)
}

fn processes(system: &impl System) -> Option<impl Iterator<Item = u32>> {
    let names = system.names("")?.into_iter();
    Some(names.filter_map(|name| name.parse().ok()))
}

fn works_in(system: &impl System, process: u32) -> Option<PathBuf> {
    system.link(&format!("{process}/cwd"))
}

fn program_file(system: &impl System, process: u32) -> Option<String> {
    let file = system.link(&format!("{process}/exe"))?;
    let name = file.file_name()?.to_string_lossy();
    Some(name.strip_suffix(DELETED).unwrap_or(&name).to_owned())
}

fn stat(system: &impl System, process: u32) -> Option<Stat> {
    let text = system.read(&format!("{process}/stat"))?;
    let text = String::from_utf8_lossy(&text);
    let (before, after) = text.rsplit_once(')')?;
    let (_, name) = before.split_once('(')?;
    let mut numbers = after.split_ascii_whitespace().skip(1).map(str::parse);
    let mut next = || numbers.next()?.ok();
    Some(Stat {
        name: name.to_owned(),
        parent: next()?,
        group: next()?,
        session: next()?,
    })
}

fn sockets(
    system: &impl System,
    process: u32,
    listening: &HashMap<u64, (IpAddr, u16)>,
) -> Vec<Socket> {
    let open = system.names(&format!("{process}/fd")).unwrap_or_default();
    open.iter()
        .filter_map(|one| {
            let file = system.link(&format!("{process}/fd/{one}"))?;
            let number = file.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?;
            let (address, port) = *listening.get(&number.parse().ok()?)?;
            Some(Socket {
                port,
                process,
                address,
            })
        })
        .collect()
}

fn listening(system: &impl System) -> Option<HashMap<u64, (IpAddr, u16)>> {
    let tables = ["net/tcp", "net/tcp6"].map(|table| system.read(table));
    if tables.iter().all(Option::is_none) {
        return None;
    }
    let texts = tables
        .iter()
        .flatten()
        .map(|text| String::from_utf8_lossy(text));
    Some(
        texts
            .flat_map(|text| text.lines().filter_map(line).collect::<Vec<_>>())
            .collect(),
    )
}

fn line(text: &str) -> Option<(u64, (IpAddr, u16))> {
    let mut fields = text.split_ascii_whitespace();
    let (address, port) = fields.nth(1)?.split_once(':')?;
    if fields.nth(1)? != LISTENS {
        return None;
    }
    let port = u16::from_str_radix(port, 16).ok()?;
    let number = fields.nth(5)?.parse().ok()?;
    Some((number, (address_of(address)?, port)))
}

fn address_of(text: &str) -> Option<IpAddr> {
    let word = |at: usize| {
        let word = u32::from_str_radix(text.get(at..at + 8)?, 16).ok()?;
        Some(word.to_ne_bytes())
    };
    match text.len() {
        8 => Some(Ipv4Addr::from(word(0)?).into()),
        32 => {
            let words = [word(0)?, word(8)?, word(16)?, word(24)?];
            let bytes: [u8; 16] = words.concat().try_into().ok()?;
            Some(Ipv6Addr::from(bytes).to_canonical())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_endian = "little")]
    fn spec_foundserver_001_as_linux_tells_it() {
        let heard = |text| line(text).map(|(number, (at, port))| (number, at.to_string(), port));
        assert_eq!(
            heard("  0: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4321 1 0 100 0 0 10 0"),
            Some((4321, "127.0.0.1".into(), 3000))
        );
        assert_eq!(
            heard("  1: 00000000000000000000000001000000:1F90 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 99 1"),
            Some((99, "::1".into(), 8080))
        );
        assert_eq!(
            heard("  2: 0100007F:0BB8 0100007F:C001 01 00000000:00000000 00:00000000 00000000  1000        0 77 1"),
            None
        );
        assert_eq!(
            heard("  sl  local_address rem_address   st tx_queue rx_queue"),
            None
        );
    }

    const TABLE: &str = "  sl  local_address\n  0: 00000000:0BB8 00000000:0000 0A 0:0 0:0 0 1000 0 70 1\n  1: 00000000:1F90 00000000:0000 0A 0:0 0:0 0 1000 0 80 1\n";

    #[derive(Default)]
    struct Recorded {
        files: HashMap<String, String>,
        links: HashMap<String, String>,
        folders: HashMap<String, Vec<String>>,
    }

    impl System for Recorded {
        fn read(&self, file: &str) -> Option<Vec<u8>> {
            self.files.get(file).map(|text| text.clone().into_bytes())
        }

        fn names(&self, folder: &str) -> Option<Vec<String>> {
            self.folders.get(folder).cloned()
        }

        fn link(&self, file: &str) -> Option<PathBuf> {
            self.links.get(file).map(PathBuf::from)
        }
    }

    impl Recorded {
        fn with(processes: &[(u32, &str, u32)]) -> Self {
            let mut all = Self::default();
            all.files.insert("net/tcp".into(), TABLE.into());
            let mut names = vec!["net".to_owned(), "self".to_owned()];
            for (process, works_in, socket) in processes {
                names.push(process.to_string());
                let stat = format!("{process} (a (b) c) S 1 {process} {process} 0");
                all.files.insert(format!("{process}/stat"), stat);
                let fd = format!("{process}/fd");
                all.links
                    .insert(format!("{fd}/3"), format!("socket:[{socket}]"));
                all.folders.insert(fd, vec!["3".into(), "4".into()]);
                all.links
                    .insert(format!("{process}/cwd"), (*works_in).into());
            }
            all.folders.insert(String::new(), names);
            all
        }

        fn ports(&self) -> Option<Vec<u16>> {
            let seen = seen_by(self, Path::new("/shop"))?;
            assert_eq!(seen.programs.len(), seen.sockets.len());
            Some(seen.sockets.iter().map(|socket| socket.port).collect())
        }
    }

    #[test]
    fn spec_foundserver_001_a_whole_look_on_linux() {
        let mut recorded = Recorded::with(&[(7, "/shop/web", 70), (8, "/shopping", 80)]);
        recorded
            .links
            .insert("7/exe".into(), "/usr/bin/node (deleted)".into());
        assert_eq!(recorded.ports(), Some(vec![3000]));
        let seen = seen_by(&recorded, Path::new("/shop")).unwrap();
        assert_eq!(seen.programs[&7].name, "node");
        assert_eq!(seen.programs[&7].below, "web");
        recorded.links.remove("7/exe");
        let seen = seen_by(&recorded, Path::new("/shop")).unwrap();
        assert_eq!(seen.programs[&7].name, "a (b) c");
    }

    #[test]
    fn spec_foundserver_001_one_that_cannot_be_read_costs_only_itself() {
        let both = || Recorded::with(&[(7, "/shop", 70), (8, "/shop", 80)]);
        assert_eq!(both().ports(), Some(vec![3000, 8080]));
        for lost in ["7/stat", "7/cwd", "7/fd", "7/fd/3"] {
            let mut recorded = both();
            recorded.files.remove(lost);
            recorded.links.remove(lost);
            recorded.folders.remove(lost);
            assert_eq!(recorded.ports(), Some(vec![8080]), "{lost}");
        }
    }

    #[test]
    fn spec_foundserver_004_linux_that_tells_nothing_is_no_empty_look() {
        let mut recorded = Recorded::with(&[]);
        assert_eq!(recorded.ports(), Some(Vec::new()));
        recorded.folders.clear();
        assert_eq!(recorded.ports(), None);
        let mut recorded = Recorded::with(&[]);
        recorded.files.clear();
        assert_eq!(recorded.ports(), None);
    }
}
