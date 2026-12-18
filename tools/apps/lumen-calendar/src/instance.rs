//! Single-instance coordination: the first process becomes the window, later invocations
//! forward their request to it and exit.

use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    str::FromStr,
};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

const SOCKET_NAME: &str = "lumen-calendar.sock";

/// What an invocation asks the calendar window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Show { date: Option<Date> },
    NewEvent { date: Option<Date> },
}

pub enum Instance {
    /// This process owns the window and receives requests from later invocations.
    Primary(Listener),
    /// The request was handed to the running window.
    Forwarded,
}

/// Becomes the primary instance, or forwards `request` to the running one.
pub fn acquire(request: &Request) -> io::Result<Instance> {
    acquire_with(Box::new(unix::SocketTransport::from_env()), request)
}

type IncomingConnection = Box<dyn Read + Send>;
type Incoming = Box<dyn Iterator<Item = io::Result<IncomingConnection>> + Send>;

/// Where instances meet. Adapters: the Unix socket, and an in-memory channel for tests.
trait Transport {
    fn connect(&self) -> io::Result<Box<dyn Write>>;
    fn bind(&self) -> io::Result<Incoming>;
    /// Removes an endpoint left behind by an instance that no longer runs.
    fn clear_stale(&self) -> io::Result<()>;
}

/// Binding first makes the bind itself the arbiter: an occupied endpoint is probed by
/// forwarding, and only an endpoint nobody answers on is cleared, so a concurrently
/// starting instance's fresh socket is never unlinked.
fn acquire_with(transport: Box<dyn Transport>, request: &Request) -> io::Result<Instance> {
    if let Some(instance) = try_bind_or_forward(transport.as_ref(), request)? {
        return Ok(instance);
    }
    transport.clear_stale()?;
    try_bind_or_forward(transport.as_ref(), request)?
        .ok_or_else(|| io::Error::new(ErrorKind::AddrInUse, "instance socket stays unreachable"))
}

/// Returns `None` when the endpoint is taken but nobody answers on it.
fn try_bind_or_forward(
    transport: &dyn Transport,
    request: &Request,
) -> io::Result<Option<Instance>> {
    match transport.bind() {
        Ok(incoming) => Ok(Some(Instance::Primary(Listener { incoming }))),
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            Ok(forward(transport, request)?.then_some(Instance::Forwarded))
        }
        Err(error) => Err(error),
    }
}

/// Returns `false` when nobody is listening.
fn forward(transport: &dyn Transport, request: &Request) -> io::Result<bool> {
    let mut connection = match transport.connect() {
        Ok(connection) => connection,
        Err(error) if is_absent(&error) => return Ok(false),
        Err(error) => return Err(error),
    };
    writeln!(connection, "{}", encode(request))?;
    connection.flush()?;
    Ok(true)
}

fn is_absent(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
    )
}

pub struct Listener {
    incoming: Incoming,
}

impl Listener {
    /// Delivers every forwarded request to `handle` on the Slint event loop.
    pub fn attach(self, handle: impl Fn(Request) + 'static) -> Result<(), slint::PlatformError> {
        let (sender, receiver) = async_channel::unbounded();
        slint::spawn_local(async move {
            while let Ok(request) = receiver.recv().await {
                handle(request);
            }
        })
        .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
        self.serve(move |request| {
            let _ = sender.send_blocking(request);
        });
        Ok(())
    }

    /// Reads requests on a background thread and passes each to `deliver`.
    fn serve(self, deliver: impl Fn(Request) + Send + 'static) {
        std::thread::spawn(move || {
            for connection in self.incoming {
                match connection {
                    Ok(connection) => read_requests(connection, &deliver),
                    Err(error) => eprintln!("lumen-calendar: instance connection failed: {error}"),
                }
            }
        });
    }
}

fn read_requests(connection: IncomingConnection, deliver: &impl Fn(Request)) {
    for line in BufReader::new(connection).lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => return eprintln!("lumen-calendar: reading request failed: {error}"),
        };
        match decode(&line) {
            Ok(request) => deliver(request),
            Err(error) => eprintln!("lumen-calendar: ignoring request {line:?}: {error}"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum WireRequest {
    Show { date: Option<String> },
    NewEvent { date: Option<String> },
}

fn encode(request: &Request) -> String {
    let wire = match *request {
        Request::Show { date } => WireRequest::Show {
            date: date.map(|date| date.to_string()),
        },
        Request::NewEvent { date } => WireRequest::NewEvent {
            date: date.map(|date| date.to_string()),
        },
    };
    serde_json::to_string(&wire).expect("requests always serialize")
}

fn decode(line: &str) -> Result<Request, String> {
    let wire: WireRequest = serde_json::from_str(line).map_err(|error| error.to_string())?;
    let parse = |date: Option<String>| {
        date.map(|date| Date::from_str(&date).map_err(|error| error.to_string()))
            .transpose()
    };
    Ok(match wire {
        WireRequest::Show { date } => Request::Show { date: parse(date)? },
        WireRequest::NewEvent { date } => Request::NewEvent { date: parse(date)? },
    })
}

mod unix {
    use std::{
        fs,
        io::{self, ErrorKind, Write},
        os::unix::net::{UnixListener, UnixStream},
        path::PathBuf,
    };

    use super::{Incoming, IncomingConnection, SOCKET_NAME, Transport};

    pub struct SocketTransport {
        path: PathBuf,
    }

    impl SocketTransport {
        pub fn new(path: PathBuf) -> Self {
            Self { path }
        }

        pub fn from_env() -> Self {
            Self::new(socket_path())
        }
    }

    /// `$XDG_RUNTIME_DIR` is per-user; the temp-dir fallback is shared, so it carries the user.
    fn socket_path() -> PathBuf {
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir).join(SOCKET_NAME),
            _ => {
                let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
                std::env::temp_dir().join(format!("{user}-{SOCKET_NAME}"))
            }
        }
    }

    impl Transport for SocketTransport {
        fn connect(&self) -> io::Result<Box<dyn Write>> {
            Ok(Box::new(UnixStream::connect(&self.path)?))
        }

        fn bind(&self) -> io::Result<Incoming> {
            let listener = UnixListener::bind(&self.path)?;
            Ok(Box::new(std::iter::from_fn(move || {
                Some(
                    listener
                        .accept()
                        .map(|(stream, _)| Box::new(stream) as IncomingConnection),
                )
            })))
        }

        fn clear_stale(&self) -> io::Result<()> {
            match fs::remove_file(&self.path) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Cursor, ErrorKind, Write},
        os::unix::net::UnixListener,
        path::PathBuf,
        sync::{
            Arc, Mutex,
            mpsc::{self, Receiver, Sender},
        },
        time::Duration,
    };

    use jiff::civil::date;

    use super::*;

    const DELIVERY_TIMEOUT: Duration = Duration::from_secs(5);

    /// Connections are byte buffers handed to the bound side when the writer is dropped.
    #[derive(Clone, Default)]
    struct MemoryTransport {
        bound: Arc<Mutex<Option<Sender<IncomingConnection>>>>,
    }

    struct MemoryConnection {
        bytes: Vec<u8>,
        sender: Sender<IncomingConnection>,
    }

    impl Write for MemoryConnection {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.bytes.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Drop for MemoryConnection {
        fn drop(&mut self) {
            let bytes = std::mem::take(&mut self.bytes);
            let _ = self.sender.send(Box::new(Cursor::new(bytes)));
        }
    }

    impl Transport for MemoryTransport {
        fn connect(&self) -> io::Result<Box<dyn Write>> {
            let sender = self.bound.lock().unwrap().clone();
            let sender = sender.ok_or(ErrorKind::ConnectionRefused)?;
            Ok(Box::new(MemoryConnection {
                bytes: Vec::new(),
                sender,
            }))
        }

        fn bind(&self) -> io::Result<Incoming> {
            let mut bound = self.bound.lock().unwrap();
            if bound.is_some() {
                return Err(ErrorKind::AddrInUse.into());
            }
            let (sender, receiver) = mpsc::channel();
            *bound = Some(sender);
            Ok(Box::new(receiver.into_iter().map(Ok)))
        }

        fn clear_stale(&self) -> io::Result<()> {
            Ok(())
        }
    }

    impl MemoryTransport {
        fn send_raw(&self, line: &str) {
            let mut connection = self.connect().unwrap();
            writeln!(connection, "{line}").unwrap();
        }
    }

    fn serve_into_channel(listener: Listener) -> Receiver<Request> {
        let (sender, receiver) = mpsc::channel();
        listener.serve(move |request| sender.send(request).unwrap());
        receiver
    }

    fn primary(instance: Instance) -> Listener {
        match instance {
            Instance::Primary(listener) => listener,
            Instance::Forwarded => panic!("expected the primary instance"),
        }
    }

    fn temp_socket(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lumen-calendar-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(SOCKET_NAME);
        let _ = std::fs::remove_file(&path);
        path
    }

    fn socket(path: &std::path::Path) -> Box<dyn Transport> {
        Box::new(unix::SocketTransport::new(path.to_path_buf()))
    }

    const SHOW: Request = Request::Show { date: None };

    #[test]
    fn first_acquire_is_primary_and_second_forwards() {
        let transport = MemoryTransport::default();
        let _listener = primary(acquire_with(Box::new(transport.clone()), &SHOW).unwrap());
        let second = acquire_with(Box::new(transport), &SHOW).unwrap();
        assert!(matches!(second, Instance::Forwarded));
    }

    #[test]
    fn forwarded_request_reaches_the_handler() {
        let transport = MemoryTransport::default();
        let received = serve_into_channel(primary(
            acquire_with(Box::new(transport.clone()), &SHOW).unwrap(),
        ));
        let request = Request::NewEvent {
            date: Some(date(2026, 12, 24)),
        };
        acquire_with(Box::new(transport), &request).unwrap();
        assert_eq!(received.recv_timeout(DELIVERY_TIMEOUT), Ok(request));
    }

    #[test]
    fn malformed_line_is_ignored_and_listener_keeps_serving() {
        let transport = MemoryTransport::default();
        let received = serve_into_channel(primary(
            acquire_with(Box::new(transport.clone()), &SHOW).unwrap(),
        ));
        transport.send_raw("not json");
        transport.send_raw(r#"{"kind":"show","date":"2026-13-45"}"#);
        acquire_with(Box::new(transport), &SHOW).unwrap();
        assert_eq!(received.recv_timeout(DELIVERY_TIMEOUT), Ok(SHOW));
    }

    #[test]
    fn unix_socket_second_acquire_forwards_to_the_first() {
        let path = temp_socket("forward");
        let received = serve_into_channel(primary(acquire_with(socket(&path), &SHOW).unwrap()));
        let request = Request::Show {
            date: Some(date(2026, 12, 24)),
        };
        let second = acquire_with(socket(&path), &request).unwrap();
        assert!(matches!(second, Instance::Forwarded));
        assert_eq!(received.recv_timeout(DELIVERY_TIMEOUT), Ok(request));
    }

    #[test]
    fn stale_socket_file_is_recovered() {
        let path = temp_socket("stale");
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        let instance = acquire_with(socket(&path), &SHOW).unwrap();
        assert!(matches!(instance, Instance::Primary(_)));
    }

    #[test]
    fn requests_round_trip_through_the_wire_format() {
        for request in [
            SHOW,
            Request::NewEvent { date: None },
            Request::NewEvent {
                date: Some(date(2027, 1, 2)),
            },
        ] {
            assert_eq!(decode(&encode(&request)), Ok(request));
        }
    }
}
