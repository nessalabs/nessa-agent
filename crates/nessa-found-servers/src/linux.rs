use crate::mine::{below, Program, Seen, Socket};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

const LISTENS: &str = "0A";
const DELETED: &str = " (deleted)";

struct Stat {
    name: String,
    parent: u32,
    group: u32,
    session: u32,
}

pub(crate) fn seen(folder: &Path) -> Option<Seen> {
    let listening = listening()?;
    let mut seen = Seen::default();
    for process in processes()? {
        let Some(below) = of(process, "cwd").and_then(|works_in| below(folder, &works_in)) else {
            continue;
        };
        let sockets = sockets(process, &listening);
        if sockets.is_empty() {
            continue;
        }
        let Some(stat) = stat(process) else {
            continue;
        };
        if let Some(leader) = self::stat(stat.group) {
            seen.parents_of_leaders.insert(stat.group, leader.parent);
        }
        let program = Program {
            parent: stat.parent,
            group: stat.group,
            session: stat.session,
            name: program_file(process).unwrap_or(stat.name),
            below,
        };
        seen.programs.insert(process, program);
        seen.sockets.extend(sockets);
    }
    Some(seen)
}

fn processes() -> Option<impl Iterator<Item = u32>> {
    let all = fs::read_dir("/proc").ok()?.flatten();
    Some(all.filter_map(|one| one.file_name().to_str()?.parse().ok()))
}

fn of(process: u32, link: &str) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{process}/{link}")).ok()
}

fn program_file(process: u32) -> Option<String> {
    let file = of(process, "exe")?;
    let name = file.file_name()?.to_string_lossy();
    Some(name.strip_suffix(DELETED).unwrap_or(&name).to_owned())
}

fn stat(process: u32) -> Option<Stat> {
    let text = fs::read(format!("/proc/{process}/stat")).ok()?;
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

fn sockets(process: u32, listening: &HashMap<u64, (IpAddr, u16)>) -> Vec<Socket> {
    let Ok(open) = fs::read_dir(format!("/proc/{process}/fd")) else {
        return Vec::new();
    };
    open.flatten()
        .filter_map(|one| {
            let file = fs::read_link(one.path()).ok()?;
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

fn listening() -> Option<HashMap<u64, (IpAddr, u16)>> {
    let first = fs::read_to_string("/proc/net/tcp").ok();
    let second = fs::read_to_string("/proc/net/tcp6").ok();
    if first.is_none() && second.is_none() {
        return None;
    }
    let all = first.iter().chain(&second);
    Some(all.flat_map(|text| text.lines().filter_map(line)).collect())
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
}
