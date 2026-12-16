use std::convert::Infallible;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use p02_telegram::Options;
use project02::{ServeFlags, Switches};
use tokio_util::sync::CancellationToken;

use crate::lines::{Log, daemon_console};

pub const DAEMON_LOG: &str = "daemon.log";

pub const CONNECTOR_LOG: &str = "telegram.log";

/// The connector drops every call in flight, so it ends at once; one that
/// hangs must not keep the daemon from its own stop.
pub const CONNECTOR_GRACE: Duration = Duration::from_secs(5);

/// A reply being written commits within seconds; a turn parked on a
/// confirmation can wait minutes, which nobody quitting an app will, and the
/// process's end is the crash the runtime recovers from.
pub const DAEMON_GRACE: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub struct Running {
    daemon: Service,
    connector: Service,
}

#[derive(Debug)]
struct Service {
    stop: CancellationToken,
    ended: Receiver<Infallible>,
}

pub fn start(home: PathBuf, logs: &Path) -> io::Result<(Running, Receiver<String>)> {
    let daemon_log = Log::begin(logs.join(DAEMON_LOG));
    let connector_log = Log::begin(logs.join(CONNECTOR_LOG));
    let (said, address) = mpsc::channel();
    let flags = ServeFlags {
        store: Some(home.clone()),
        // Installing the app was the person's consent to a store.
        init: true,
    };
    let daemon = Service::spawn("daemon", move |stop| {
        let mut console = daemon_console(daemon_log, said);

        project02::serve(flags, Switches::default(), &mut console, || Ok(stop));
    })?;
    let connector = match connector(home, connector_log) {
        Ok(connector) => connector,
        Err(error) => {
            daemon.stop_within(DAEMON_GRACE);
            return Err(error);
        }
    };

    Ok((Running { daemon, connector }, address))
}

impl Running {
    /// The connector first, while the daemon still answers it: the order
    /// that loses nothing.
    pub fn stop(self) {
        self.connector.stop_within(CONNECTOR_GRACE);
        self.daemon.stop_within(DAEMON_GRACE);
    }
}

impl Service {
    fn spawn(
        name: &str,
        work: impl FnOnce(CancellationToken) + Send + 'static,
    ) -> io::Result<Self> {
        let stop = CancellationToken::new();
        let listening = stop.clone();
        let (ending, ended) = mpsc::channel();

        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                work(listening);
                drop(ending);
            })?;

        Ok(Self { stop, ended })
    }

    fn stop_within(self, grace: Duration) {
        self.stop.cancel();

        let _ = self.ended.recv_timeout(grace);
    }
}

fn connector(home: PathBuf, log: Log) -> io::Result<Service> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    Service::spawn("telegram", move |stop| {
        runtime.block_on(p02_telegram::run(Options::new(home), Arc::new(log), stop));
        // What still runs on its blocking pool, such as a name lookup, is
        // nothing the stop waits for.
        runtime.shutdown_background();
    })
}
