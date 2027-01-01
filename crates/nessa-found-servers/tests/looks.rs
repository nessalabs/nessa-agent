#![cfg(any(target_os = "linux", target_os = "macos"))]

use nessa_found_servers::answer;
use nessa_found_servers_talk::{
    Answer, Listening, Question, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

const ROLE: &str = "NESSA_TEST_SERVER";
const NOBODY: u32 = u32::MAX;

#[test]
fn serves() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    let _below = match role.split_once('>') {
        Some((how, role)) => {
            let mut below = server_program(&std::env::current_exe().unwrap(), role);
            if how == "alone" {
                below.process_group(0);
            }
            Some(below.stdin(Stdio::inherit()).spawn().unwrap())
        }
        None => {
            let open = TcpListener::bind(&role).unwrap();
            println!("port {}", open.local_addr().unwrap().port());
            std::io::stdout().flush().unwrap();
            std::mem::forget(open);
            None
        }
    };
    std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
    std::process::exit(0);
}

fn server_program(file: &Path, role: &str) -> Command {
    let mut program = Command::new(file);
    program
        .args(["--exact", "serves", "--nocapture", "a-secret-argument"])
        .env(ROLE, role);
    program
}

struct Server {
    child: Child,
    port: u16,
    stays: Option<ChildStdin>,
    _said: BufReader<ChildStdout>,
}

impl Server {
    fn start(mut program: Command, folder: &Path) -> Self {
        let program = program.current_dir(folder).stdin(Stdio::piped());
        let mut child = program.stdout(Stdio::piped()).spawn().unwrap();
        let mut said = BufReader::new(child.stdout.take().unwrap());
        let port = said.by_ref().lines().find_map(|line| {
            let line = line.unwrap();
            line.rsplit_once("port ")?.1.parse().ok()
        });
        Self {
            port: port.expect("it listens"),
            stays: child.stdin.take(),
            _said: said,
            child,
        }
    }

    fn of(role: &str, folder: &Path) -> Self {
        Self::start(
            server_program(&std::env::current_exe().unwrap(), role),
            folder,
        )
    }

    fn at(address: &str, folder: &Path) -> Self {
        Self::of(address, folder)
    }

    fn end(&mut self) {
        drop(self.stays.take());
        self.child.wait().unwrap();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.end();
    }
}

const HERE: &str = "127.0.0.1:0";

struct Folder {
    _all: tempfile::TempDir,
    shop: PathBuf,
}

fn folder() -> Folder {
    let all = tempfile::tempdir().unwrap();
    let shop = all.path().join("shop");
    std::fs::create_dir_all(shop.join("apps/web")).unwrap();
    std::fs::create_dir(all.path().join("shop-two")).unwrap();
    Folder { _all: all, shop }
}

fn look(folder: &Path, nessa: u32) -> Vec<Listening> {
    let folder = folder.to_str().unwrap().to_owned();
    match answer(&Question { folder, nessa }) {
        Answer::Found { listeners, more } => {
            assert!(!more);
            listeners
        }
        Answer::CouldNotLook => panic!("it looks"),
    }
}

fn ports(folder: &Path, nessa: u32) -> Vec<u16> {
    look(folder, nessa).iter().map(|one| one.port).collect()
}

#[test]
fn spec_foundserver_001_in_the_folder() {
    let folder = folder();
    let mut server = Server::at(HERE, &folder.shop);
    let found = look(&folder.shop, NOBODY);
    let [one] = found.as_slice() else {
        panic!("one server: {found:?}");
    };
    assert_eq!((one.process, one.port), (server.child.id(), server.port));
    assert_eq!(one.address, "127.0.0.1".parse::<IpAddr>().unwrap());
    assert_eq!(one.folder, "");
    assert!(one.program.starts_with("looks-"), "{}", one.program);
    server.end();
    assert_eq!(look(&folder.shop, NOBODY), []);
}

#[test]
fn spec_foundserver_001_below_it() {
    let folder = folder();
    let web = folder.shop.join("apps/web");
    let server = Server::at("0.0.0.0:0", &web);
    let found = look(&folder.shop, NOBODY);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].port, server.port);
    assert_eq!(found[0].folder, "apps/web");
    assert!(found[0].address.is_unspecified());
}

#[test]
fn spec_foundserver_001_next_to_it_left_out() {
    let folder = folder();
    let _next = Server::at(HERE, &folder.shop.with_file_name("shop-two"));
    let _above = Server::at(HERE, folder.shop.parent().unwrap());
    assert_eq!(look(&folder.shop, NOBODY), []);
}

#[test]
fn spec_foundserver_001_through_a_link() {
    let folder = folder();
    let link = folder.shop.with_file_name("link");
    std::os::unix::fs::symlink(&folder.shop, &link).unwrap();
    let server = Server::at(HERE, &link);
    assert_eq!(ports(&folder.shop, NOBODY), [server.port]);
    assert_eq!(ports(&link, NOBODY), [server.port]);
}

#[test]
fn spec_foundserver_001_nothing_listens() {
    let folder = folder();
    assert_eq!(look(&folder.shop, NOBODY), []);
    let gone = folder.shop.join("gone").to_str().unwrap().to_owned();
    let asked = Question {
        folder: gone,
        nessa: NOBODY,
    };
    assert_eq!(answer(&asked), Answer::CouldNotLook);
}

#[test]
fn spec_foundserver_001_odd_names() {
    let folder = folder();
    let odd = folder.shop.join("my (shop) café");
    std::fs::create_dir(&odd).unwrap();
    let this = std::env::current_exe().unwrap();
    let beside = tempfile::tempdir_in(this.parent().unwrap()).unwrap();
    let file = beside.path().join("a) 1 S (b");
    std::fs::hard_link(&this, &file).unwrap();
    let _server = Server::start(server_program(&file, HERE), &odd);
    let found = look(&folder.shop, NOBODY);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].folder, "my (shop) café");
    assert_eq!(found[0].program, "a) 1 S (b");
}

#[test]
fn spec_foundserver_002_gateway_left_out() {
    let folder = folder();
    let server = Server::at(HERE, &folder.shop);
    assert!(ports(&folder.shop, server.child.id()).is_empty());
    assert!(ports(&folder.shop, std::process::id()).is_empty());
}

#[test]
fn spec_foundserver_002_agent_left_out() {
    let folder = folder();
    let role = format!("together>{HERE}");
    let mut agent = server_program(&std::env::current_exe().unwrap(), &role);
    agent.process_group(0);
    let server = Server::start(agent, &folder.shop);
    assert_eq!(ports(&folder.shop, NOBODY), [server.port]);
    assert!(ports(&folder.shop, std::process::id()).is_empty());
}

#[test]
fn spec_foundserver_002_left_behind_shown() {
    let folder = folder();
    let server = Server::of(&format!("alone>{HERE}"), &folder.shop);
    assert_eq!(ports(&folder.shop, std::process::id()), [server.port]);
}

#[test]
fn spec_foundserver_006_no_command() {
    let folder = folder();
    let _server = Server::at(HERE, &folder.shop);
    let asked = Question {
        folder: folder.shop.to_str().unwrap().to_owned(),
        nessa: NOBODY,
    };
    let told = serde_json::to_string(&answer(&asked)).unwrap();
    assert!(told.contains("looks-"), "{told}");
    assert!(!told.contains("a-secret-argument"), "{told}");
}

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nessa-find-servers"))
}

#[test]
fn spec_foundserver_001_the_program_tells_it_once() {
    let folder = folder();
    let server = Server::at(HERE, &folder.shop);
    let asked = Question {
        folder: folder.shop.to_str().unwrap().to_owned(),
        nessa: NOBODY,
    };
    let asked = serde_json::to_string(&asked).unwrap();
    let began = Instant::now();
    let said = program().env(QUESTION_VARIABLE, asked).output().unwrap();
    assert!(said.status.success());
    assert!(began.elapsed() < MOST_FOR_THE_PROGRAM);
    let Answer::Found { listeners, .. } = serde_json::from_slice(&said.stdout).unwrap() else {
        panic!("it looks");
    };
    assert_eq!(listeners[0].port, server.port);
    let said = program()
        .env(QUESTION_VARIABLE, "nonsense")
        .output()
        .unwrap();
    let answer: Answer = serde_json::from_slice(&said.stdout).unwrap();
    assert_eq!(answer, Answer::CouldNotLook);
}
