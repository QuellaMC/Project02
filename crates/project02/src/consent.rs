use std::io::{self, BufRead as _, IsTerminal as _};
use std::time::Duration;

use p02_config::create_home_document;
use p02_shared::{left_by_another_program, list_directory};
use p02_store::{Home, StorageError};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::Console;

#[derive(Debug)]
pub(crate) enum Unconsented {
    Declined(String),
    Unmade(StorageError),
}

pub(crate) async fn ensure_store(
    home: &Home,
    init: bool,
    settings_wait: Duration,
    stop: &CancellationToken,
    console: &mut Console,
) -> Result<(), Unconsented> {
    if !holds_nothing(home) {
        return Ok(());
    }

    let root = home.root().display();

    if !init
        && !agrees(
            &format!("No Project02 store at \"{root}\". Create one there? [y/N] "),
            stop,
            console,
        )
        .await
    {
        return Err(Unconsented::Declined(format!(
            "No Project02 store at \"{root}\". Re-run with --init to create one there, or pass \
             --store to point at an existing store."
        )));
    }

    home.ensure().map_err(Unconsented::Unmade)?;
    create_home_document(home, settings_wait).map_err(Unconsented::Unmade)
}

fn holds_nothing(home: &Home) -> bool {
    match list_directory(home.root()) {
        Ok(entries) => entries
            .iter()
            .all(|(name, _)| left_by_another_program(name)),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

async fn agrees(question: &str, stop: &CancellationToken, console: &mut Console) -> bool {
    if !io::stdin().is_terminal() {
        return false;
    }

    console.ask(question);

    let (answered, answer) = oneshot::channel();
    // A read of the terminal cannot be called off: one a stop overtakes
    // ends with the process.
    let reading = std::thread::Builder::new().spawn(move || {
        let mut line = String::new();
        let read = io::stdin().lock().read_line(&mut line);

        let _ = answered.send(read.map(|_| line));
    });
    let line = match reading {
        Ok(_) => tokio::select! {
            biased;
            () = stop.cancelled() => None,
            answer = answer => answer.ok().and_then(Result::ok),
        },
        Err(_) => None,
    };

    // The person's own line ends the question's; anything else would leave
    // what serve says next beside it.
    if !line.as_deref().is_some_and(|line| line.ends_with('\n')) {
        console.say("");
    }

    line.is_some_and(|line| matches!(line.trim().to_lowercase().as_str(), "y" | "yes"))
}
