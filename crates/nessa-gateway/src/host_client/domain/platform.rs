pub const BUNDLE_TARGET: &str = "linux-x86_64";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    pub system: String,
    pub machine: String,
    pub libc: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformRefusal(pub String);

fn numbers(text: &str) -> Vec<u64> {
    text.split(['.', '-', '+'])
        .map_while(|part| part.parse().ok())
        .collect()
}

pub fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

impl Platform {
    pub fn runs(&self, glibc: Option<&str>) -> Result<(), PlatformRefusal> {
        let target = format!(
            "{}-{}",
            self.system.to_ascii_lowercase(),
            self.machine.replace("amd64", "x86_64")
        );
        if target != BUNDLE_TARGET {
            return Err(PlatformRefusal(format!(
                "the host is {} {}; the bundle is built for {BUNDLE_TARGET}",
                self.system, self.machine
            )));
        }
        let Some(needed) = glibc else {
            return Ok(());
        };
        let Some(found) = self.libc.strip_prefix("glibc ") else {
            return Err(PlatformRefusal(format!(
                "the host has no glibc (it reports {:?}); the bundle needs glibc {needed}",
                self.libc
            )));
        };
        if newer(needed, found) {
            return Err(PlatformRefusal(format!(
                "the host has glibc {found}; the bundle needs {needed} or newer"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(system: &str, machine: &str, libc: &str) -> Platform {
        Platform {
            system: system.into(),
            machine: machine.into(),
            libc: libc.into(),
        }
    }

    #[test]
    fn the_bundle_runs_on_linux_x86_64_with_a_new_enough_glibc() {
        assert!(host("Linux", "x86_64", "glibc 2.35")
            .runs(Some("2.28"))
            .is_ok());
        assert!(host("Linux", "x86_64", "glibc 2.28")
            .runs(Some("2.28"))
            .is_ok());
        assert!(host("Linux", "x86_64", "").runs(None).is_ok());
        assert!(host("Linux", "x86_64", "glibc 2.17")
            .runs(Some("2.28"))
            .is_err());
        assert!(host("Linux", "x86_64", "").runs(Some("2.28")).is_err());
        assert!(host("Linux", "aarch64", "glibc 2.35")
            .runs(Some("2.28"))
            .is_err());
        assert!(host("Darwin", "x86_64", "").runs(None).is_err());
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.99.0"));
        assert!(!newer("0.2.2", "0.2.2"));
        assert!(!newer("0.2.1", "0.2.2"));
        assert!(newer("2.35", "2.28"));
    }
}
