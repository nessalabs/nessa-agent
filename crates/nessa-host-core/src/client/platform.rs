pub const BUNDLE_TARGETS: [&str; 2] = ["linux-x86_64", "linux-aarch64"];

const ELF_MACHINES: [(u16, &str); 2] = [(0x3e, BUNDLE_TARGETS[0]), (0xb7, BUNDLE_TARGETS[1])];

pub fn bundle_target_of_elf(machine: u16) -> Option<&'static str> {
    ELF_MACHINES
        .into_iter()
        .find_map(|(code, target)| (code == machine).then_some(target))
}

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
    pub fn bundle_target(&self) -> Result<&'static str, PlatformRefusal> {
        let machine = match self.machine.as_str() {
            "x86_64" | "amd64" => "x86_64",
            "aarch64" | "arm64" => "aarch64",
            other => other,
        };
        let target = format!("{}-{machine}", self.system.to_ascii_lowercase());
        BUNDLE_TARGETS
            .into_iter()
            .find(|known| *known == target)
            .ok_or_else(|| {
                PlatformRefusal(format!(
                    "the host is {} {}; bundles are built for {}",
                    self.system,
                    self.machine,
                    BUNDLE_TARGETS.join(" and ")
                ))
            })
    }

    pub fn runs(&self, bundle: &str, glibc: Option<&str>) -> Result<(), PlatformRefusal> {
        let own = self.bundle_target()?;
        if own != bundle {
            return Err(PlatformRefusal(format!(
                "the host is {} {}; the bundle is built for {bundle}",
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
    fn every_built_machine_has_one_elf_machine() {
        for target in BUNDLE_TARGETS {
            let codes: Vec<u16> = ELF_MACHINES
                .into_iter()
                .filter(|(_, named)| *named == target)
                .map(|(code, _)| code)
                .collect();
            assert_eq!(codes.len(), 1, "{target}");
            assert_eq!(bundle_target_of_elf(codes[0]), Some(target));
        }
        assert_eq!(bundle_target_of_elf(0x28), None);
    }

    #[test]
    fn the_unsupported_platform_advice_names_every_built_machine() {
        let advice = crate::client::Cause::UnsupportedPlatform.advice();
        for target in BUNDLE_TARGETS {
            let machine = target.trim_start_matches("linux-");
            assert!(advice.contains(machine), "{advice} misses {machine}");
        }
    }

    #[test]
    fn each_linux_machine_names_its_own_bundle() {
        for (machine, target) in [
            ("x86_64", "linux-x86_64"),
            ("amd64", "linux-x86_64"),
            ("aarch64", "linux-aarch64"),
            ("arm64", "linux-aarch64"),
        ] {
            assert_eq!(host("Linux", machine, "").bundle_target(), Ok(target));
        }
        for (system, machine) in [
            ("Linux", "armv7l"),
            ("Linux", "riscv64"),
            ("Linux", "i686"),
            ("Darwin", "arm64"),
            ("FreeBSD", "amd64"),
        ] {
            assert!(host(system, machine, "").bundle_target().is_err());
        }
    }

    #[test]
    fn a_bundle_runs_only_on_its_machine_with_a_new_enough_glibc() {
        let machines = ["x86_64", "amd64", "aarch64", "arm64", "armv7l"];
        let libcs = [
            "glibc 2.17",
            "glibc 2.26",
            "glibc 2.28",
            "glibc 2.35",
            "musl",
            "",
        ];
        let floors = [None, Some("2.28")];
        for machine in machines {
            for libc in libcs {
                for bundle in BUNDLE_TARGETS {
                    for floor in floors {
                        let platform = host("Linux", machine, libc);
                        let same = platform.bundle_target() == Ok(bundle);
                        let new_enough = match (floor, libc.strip_prefix("glibc ")) {
                            (None, _) => true,
                            (Some(needed), Some(found)) => !newer(needed, found),
                            (Some(_), None) => false,
                        };
                        assert_eq!(
                            platform.runs(bundle, floor).is_ok(),
                            same && new_enough,
                            "{machine} {libc:?} {bundle} {floor:?}"
                        );
                    }
                }
            }
        }
        assert!(host("Darwin", "x86_64", "")
            .runs("linux-x86_64", None)
            .is_err());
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
