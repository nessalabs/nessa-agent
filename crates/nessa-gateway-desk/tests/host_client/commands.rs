use super::*;
use crate::host_client::application::{HostReading, LocalBundle, Target};
use nessa_host_core::client::Platform;
use std::cell::RefCell;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    revoked: Vec<String>,
    refuse: Option<&'static str>,
}

struct Link(RefCell<Host>);

impl HostLink for Link {
    fn platform(&mut self) -> Result<Platform, LinkFailure> {
        unreachable!()
    }
    fn probe(&mut self) -> Result<HostReading, LinkFailure> {
        Ok(HostReading {
            platform: Platform {
                system: "Linux".into(),
                machine: "x86_64".into(),
                libc: "glibc 2.35".into(),
            },
            status: Some(json!({"listening": {"gatewayId": "g1"}})),
        })
    }
    fn upload(&mut self, _: &LocalBundle) -> Result<String, LinkFailure> {
        unreachable!()
    }
    fn service(&mut self, _: &Program, args: &[&str]) -> Result<Value, LinkFailure> {
        let mut host = self.0.borrow_mut();
        host.calls.push(args.join(" "));
        if host.refuse == Some(args[0]) {
            return Err(LinkFailure::Refused(
                Cause::Host(nessa_host_core::install::Refusal::NamespaceInUse),
                "held".into(),
            ));
        }
        Ok(match args[0] {
            "status" => json!({"serving": true, "listening": {"socket": "/run/g.sock"}}),
            "login-code" => json!({"code": "a".repeat(64), "credentialId": "browser-1"}),
            "revoke" => {
                host.revoked.push(args[2].to_owned());
                json!({})
            }
            _ => json!({"uninstalled": true}),
        })
    }
    fn forward(&mut self, _: &str) -> Result<std::net::SocketAddr, LinkFailure> {
        Ok("127.0.0.1:41000".parse().unwrap())
    }

    fn unforward(&mut self) {}

    fn discard(&mut self, _: &str) {}
}

#[derive(Default)]
struct Laptop(Vec<RemoteRow>);

impl Registry for Laptop {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure> {
        Ok(self.0.clone())
    }
    fn credential(&mut self, _: &str) -> Result<String, RegistryFailure> {
        Ok(String::new())
    }
    fn add(&mut self, _: super::super::NewRemote) -> Result<RemoteRow, RegistryFailure> {
        unreachable!()
    }
    fn remove(&mut self, id: &str) -> Result<(), RegistryFailure> {
        self.0.retain(|row| row.id != id);
        Ok(())
    }
    fn client_key(&mut self) -> Result<String, RegistryFailure> {
        Ok("k".into())
    }
}

fn row() -> RemoteRow {
    RemoteRow {
        id: "r1".into(),
        ssh_alias: "box".into(),
        gateway_id: "g1".into(),
        build_version: "0.2.2".into(),
        local_port: 5,
        added_at: 1,
    }
}

struct Browser(RefCell<Vec<String>>, bool);

impl BrowserOpener for Browser {
    fn open(&self, link: &str) -> Result<(), String> {
        self.0.borrow_mut().push(link.to_owned());
        if self.1 {
            Ok(())
        } else {
            Err("no browser".into())
        }
    }
}

#[test]
fn remove_forgets_the_host_and_uninstalls_only_when_asked() {
    let mut link = Link(RefCell::default());
    let mut laptop = Laptop(vec![row()]);
    assert!(remove_host("box", None, &mut laptop).is_ok());
    assert!(laptop.0.is_empty());
    assert!(link.0.borrow().calls.is_empty());
    assert_eq!(
        remove_host("box", None, &mut laptop).refusal(),
        Some("not_added")
    );
    let mut laptop = Laptop(vec![row()]);
    assert!(remove_host("box", Some((true, &mut link)), &mut laptop).is_ok());
    assert_eq!(link.0.borrow().calls, ["uninstall --purge --gateway g1"]);
    let mut link = Link(RefCell::default());
    assert!(remove_host("box", Some((false, &mut link)), &mut Laptop(vec![])).is_ok());
    assert_eq!(link.0.borrow().calls, ["uninstall"]);
}

#[test]
fn a_name_that_reaches_another_gateway_is_neither_uninstalled_nor_opened() {
    let moved = RemoteRow {
        gateway_id: "g2".into(),
        ..row()
    };
    let mut link = Link(RefCell::default());
    let mut laptop = Laptop(vec![moved.clone()]);
    let receipt = remove_host("box", Some((true, &mut link)), &mut laptop);
    assert_eq!(receipt.refusal(), Some("wrong_gateway"), "{receipt:?}");
    assert_eq!(laptop.0.len(), 1);
    let browser = Browser(RefCell::default(), true);
    let refused = open_host("box", &mut link, &browser, &mut Laptop(vec![moved])).unwrap_err();
    assert_eq!(refused.refusal(), Some("wrong_gateway"));
    assert!(link.0.borrow().calls.is_empty());
    assert!(browser.0.borrow().is_empty());
}

#[test]
fn a_refused_uninstall_keeps_the_registration() {
    let mut link = Link(RefCell::new(Host {
        refuse: Some("uninstall"),
        ..Host::default()
    }));
    let mut laptop = Laptop(vec![row()]);
    let receipt = remove_host("box", Some((false, &mut link)), &mut laptop);
    assert_eq!(receipt.refusal(), Some("namespace_in_use"));
    assert_eq!(laptop.0.len(), 1);
}

#[test]
fn open_hands_the_browser_a_one_time_link_and_ending_revokes_it() {
    let mut link = Link(RefCell::default());
    let browser = Browser(RefCell::default(), true);
    let (session, page) = open_host("box", &mut link, &browser, &mut Laptop(vec![row()])).unwrap();
    assert_eq!(page, "http://127.0.0.1:41000/");
    assert_eq!(
        browser.0.borrow()[0],
        format!("http://127.0.0.1:41000/#login={}", "a".repeat(64))
    );
    assert!(session.end(&mut link).is_ok());
    assert_eq!(link.0.borrow().revoked, ["browser-1"]);
}

#[test]
fn a_browser_that_will_not_open_revokes_the_code_it_was_given() {
    let mut link = Link(RefCell::default());
    let browser = Browser(RefCell::default(), false);
    assert!(open_host("box", &mut link, &browser, &mut Laptop(vec![row()])).is_err());
    assert_eq!(link.0.borrow().revoked, ["browser-1"]);
}

#[test]
fn status_says_whether_the_host_runs_the_registered_gateway() {
    let mut link = Link(RefCell::default());
    let receipt = host_status("box", &mut link, &mut Laptop(vec![row()]));
    assert_eq!(receipt.body()["matches"], true);
    assert_eq!(receipt.body()["added"], true);
    let receipt = host_status("box", &mut link, &mut Laptop::default());
    assert_eq!(receipt.body()["added"], false);
}

struct Hosts;

impl SshHosts for Hosts {
    fn names(&self) -> Vec<String> {
        vec!["box".into(), "lab".into()]
    }
    fn resolve(&self, alias: &str) -> Result<String, String> {
        Ok(format!("me@{alias}:22"))
    }
}

#[test]
fn list_marks_added_hosts_and_says_unknown_when_the_laptop_is_down() {
    let receipt = list_hosts(&Hosts, &mut Laptop(vec![row()]));
    let hosts = receipt.body()["hosts"].as_array().unwrap();
    assert_eq!(hosts[0]["added"], true);
    assert_eq!(hosts[1]["added"], false);
    assert_eq!(hosts[0]["resolves"], "me@box:22");

    struct Down;
    impl Registry for Down {
        fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure> {
            Err(RegistryFailure::Unavailable("down".into()))
        }
        fn credential(&mut self, _: &str) -> Result<String, RegistryFailure> {
            unreachable!()
        }
        fn add(&mut self, _: super::super::NewRemote) -> Result<RemoteRow, RegistryFailure> {
            unreachable!()
        }
        fn remove(&mut self, _: &str) -> Result<(), RegistryFailure> {
            unreachable!()
        }
        fn client_key(&mut self) -> Result<String, RegistryFailure> {
            unreachable!()
        }
    }
    let receipt = list_hosts(&Hosts, &mut Down);
    assert_eq!(receipt.body()["hosts"][0]["added"], Value::Null);
    assert_eq!(receipt.body()["registryReachable"], false);
    let _ = Target {
        bundle: String::new(),
        version: String::new(),
        sha256: String::new(),
        glibc: None,
    };
}
