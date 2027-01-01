use crate::mine::Socket;
use std::collections::HashMap;
use std::ffi::OsString;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

pub(crate) struct Heard {
    pub(crate) parent: u32,
    pub(crate) group: u32,
    pub(crate) name: String,
}

#[derive(Default)]
pub(crate) struct Listeners {
    pub(crate) programs: HashMap<u32, Heard>,
    pub(crate) sockets: Vec<Socket>,
}

#[derive(Default)]
pub(crate) struct Place {
    pub(crate) parent: u32,
    pub(crate) works_in: Option<PathBuf>,
}

fn fields(text: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let lines = text.split(|byte| *byte == b'\n');
    lines.filter_map(|line| line.split_first().map(|(name, value)| (*name, value)))
}

fn number(value: &[u8]) -> Option<u32> {
    std::str::from_utf8(value).ok()?.parse().ok()
}

pub(crate) fn listeners(text: &[u8]) -> Listeners {
    let mut all = Listeners::default();
    let (mut process, mut kind) = (None, None);
    for (name, value) in fields(text) {
        if name == b'p' {
            (process, kind) = (number(value), None);
            continue;
        }
        let Some(process) = process else {
            continue;
        };
        let program = all.programs.entry(process).or_insert(Heard {
            parent: 0,
            group: 0,
            name: String::new(),
        });
        match name {
            b'g' => program.group = number(value).unwrap_or_default(),
            b'R' => program.parent = number(value).unwrap_or_default(),
            b'c' => program.name = String::from_utf8_lossy(&written(value)).into_owned(),
            b't' => kind = Some(value),
            b'n' => all.sockets.extend(socket(process, kind, value)),
            _ => {}
        }
    }
    all
}

pub(crate) fn places(text: &[u8]) -> HashMap<u32, Place> {
    let mut all: HashMap<u32, Place> = HashMap::new();
    let mut process = None;
    for (name, value) in fields(text) {
        if name == b'p' {
            process = number(value);
        }
        let Some(place) = process.map(|process| all.entry(process).or_default()) else {
            continue;
        };
        match name {
            b'R' => place.parent = number(value).unwrap_or_default(),
            b'n' => place.works_in = Some(OsString::from_vec(written(value)).into()),
            _ => {}
        }
    }
    all
}

fn socket(process: u32, kind: Option<&[u8]>, name: &[u8]) -> Option<Socket> {
    let (address, port) = std::str::from_utf8(name).ok()?.rsplit_once(':')?;
    let address: IpAddr = match address {
        "*" if kind == Some(b"IPv6") => Ipv6Addr::UNSPECIFIED.into(),
        "*" => Ipv4Addr::UNSPECIFIED.into(),
        other => without_zone(other.trim_matches(['[', ']'])).parse().ok()?,
    };
    Some(Socket {
        port: port.parse().ok()?,
        process,
        address: address.to_canonical(),
    })
}

fn without_zone(address: &str) -> &str {
    address
        .split_once('%')
        .map_or(address, |(before, _)| before)
}

fn written(shown: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(shown.len());
    let mut rest = shown;
    while let Some((first, after)) = rest.split_first() {
        let hidden = (*first == b'\\').then(|| hidden(after)).flatten();
        let (byte, length) = hidden.unwrap_or((*first, 0));
        bytes.push(byte);
        rest = &after[length..];
    }
    bytes
}

fn hidden(after: &[u8]) -> Option<(u8, usize)> {
    let byte = match after.first()? {
        b'\\' => b'\\',
        b'b' => 0x08,
        b'f' => 0x0c,
        b'n' => b'\n',
        b'r' => b'\r',
        b't' => b'\t',
        b'x' => {
            let digits = std::str::from_utf8(after.get(1..3)?).ok()?;
            return Some((u8::from_str_radix(digits, 16).ok()?, 3));
        }
        _ => return None,
    };
    Some((byte, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const LISTENING: &[u8] = b"p477\ng470\nR1\ncnode\nf23\ntIPv6\nn*:3000\nf24\ntIPv4\nn127.0.0.1:3001\np512\ng512\nR477\ncMy\\x20Serv\\xc3\\xa9r\nf3\ntIPv4\nn*:8080\nf4\ntIPv6\nn[::1]:8080\nf5\ntIPv6\nn[fe80:1::1%lo0]:9000\nf6\ntIPv4\nn127.0.0.1:https\n";
    const PLACES: &[u8] =
        b"p470\nR12\nfcwd\nn/\np512\nR477\nfcwd\nn/Users/ada/My\\x20Shop/caf\\xc3\\xa9\n";

    #[test]
    fn spec_foundserver_001_as_macos_tells_it() {
        let heard = listeners(LISTENING);
        let node = &heard.programs[&477];
        assert_eq!(
            (node.parent, node.group, node.name.as_str()),
            (1, 470, "node")
        );
        assert_eq!(heard.programs[&512].name, "My Servér");
        let sockets: Vec<_> = heard
            .sockets
            .iter()
            .map(|one| (one.process, one.address.to_string(), one.port))
            .collect();
        assert_eq!(
            sockets,
            [
                (477, "::".into(), 3000),
                (477, "127.0.0.1".into(), 3001),
                (512, "0.0.0.0".into(), 8080),
                (512, "::1".into(), 8080),
                (512, "fe80:1::1".into(), 9000),
            ]
        );
        let places = places(PLACES);
        assert_eq!(places[&470].parent, 12);
        assert_eq!(
            places[&512].works_in.as_deref(),
            Some(Path::new("/Users/ada/My Shop/café"))
        );
    }

    #[test]
    fn spec_foundserver_001_what_is_cut_short_is_no_trouble() {
        for end in 0..LISTENING.len() {
            listeners(&LISTENING[..end]);
        }
        for end in 0..PLACES.len() {
            places(&PLACES[..end]);
        }
        assert_eq!(written(br"a\xzz\x2"), br"a\xzz\x2");
    }

    #[test]
    fn spec_foundserver_001_odd_names_from_macos() {
        assert_eq!(written(br"a\\x41\tb\x41"), b"a\\x41\tbA");
    }
}
