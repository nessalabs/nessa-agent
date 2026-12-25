use super::*;
use std::{
    io::Write,
    sync::{Arc, Mutex},
};
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Log {
    type Writer = Log;
    fn make_writer(&'a self) -> Log {
        self.clone()
    }
}

struct Answers(Mutex<Vec<io::Result<Option<GatewayEndpoint>>>>);

impl EndpointDiscovery for Answers {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>> {
        self.0.lock().unwrap().remove(0)
    }
}

fn other_process() -> io::Result<Option<GatewayEndpoint>> {
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "published gateway endpoint belongs to a different process",
    ))
}

#[test]
fn spec_gwhome_003_a_refused_endpoint_is_logged_once_with_its_reason_until_the_answer_changes() {
    let log = Log::default();
    let discovery = ReportedEndpointDiscovery::new(
        PathBuf::from("/data/dev/logs"),
        Answers(Mutex::new(vec![
            other_process(),
            other_process(),
            Err(io::Error::from(io::ErrorKind::ConnectionRefused)),
            Ok(None),
            other_process(),
        ])),
    );
    let subscriber = tracing_subscriber::fmt()
        .with_writer(log.clone())
        .with_ansi(false)
        .finish();
    let answers: Vec<_> = tracing::subscriber::with_default(subscriber, || {
        (0..5).map(|_| discovery.discover().is_err()).collect()
    });
    assert_eq!(answers, [true, true, true, false, true]);
    let written = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = written.lines().collect();
    assert_eq!(lines.len(), 3, "{written}");
    assert!(lines
        .iter()
        .all(|line| line.contains("nessa.launch") && line.contains("/data/dev/logs")));
    assert!(lines[0].contains("belongs to a different process"));
    assert!(lines[1].contains("ConnectionRefused"));
    assert!(lines[2].contains("belongs to a different process"));
}
