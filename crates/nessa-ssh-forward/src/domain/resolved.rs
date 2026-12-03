/// What `ssh -G <alias>` resolves a host name to: exactly what ssh would
/// connect to, read from OpenSSH itself rather than from the config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub hostname: String,
    pub user: String,
    pub port: String,
}

/// Read `ssh -G`'s output: one lowercase keyword and its value per line.
pub fn resolved_from(text: &str) -> Resolved {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| {
                let (keyword, value) = line.split_once(' ')?;
                (keyword == key).then(|| value.trim().to_owned())
            })
            .unwrap_or_default()
    };
    Resolved {
        hostname: value("hostname"),
        user: value("user"),
        port: value("port"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_g_output_is_read_by_keyword() {
        let text = "host box\nuser someone\nhostname 10.0.0.2\nport 2222\nhostkeyalias box\n";
        assert_eq!(
            resolved_from(text),
            Resolved {
                hostname: "10.0.0.2".into(),
                user: "someone".into(),
                port: "2222".into(),
            }
        );
    }
}
