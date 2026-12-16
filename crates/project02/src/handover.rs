//! A holder that does not answer is on its way out, since its socket
//! closes before its lease goes, on its way up, since its lease is taken
//! before its socket binds, or gone: it is waited for, so a stop then a
//! start takes the home over and a start twice hands the address back.

use std::num::NonZeroU32;
use std::process::ExitCode;
use std::time::Duration;

use p02_gateway::{Claim, ClaimOutcome};
use p02_shared::{DaemonRecord, http_client};
use p02_store::Home;
use serde_json::Value;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::Console;
use crate::serve::{address_line, failed};

const RETRY: Duration = Duration::from_millis(500);

const HOLD: Duration = Duration::from_secs(30);

const PROBE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub(crate) enum HandedOver {
    Claimed(Claim),
    Ended(ExitCode),
}

enum Asked {
    Running {
        line: String,
        pid: Option<NonZeroU32>,
    },
    Stopping,
    Silent,
}

pub(crate) async fn hand_over(
    home: &Home,
    mut record: Option<DaemonRecord>,
    stop: &CancellationToken,
    console: &mut Console,
) -> HandedOver {
    let client = match http_client().build() {
        Ok(client) => client,
        Err(error) => return HandedOver::Ended(failed(console, &error)),
    };
    let deadline = Instant::now() + HOLD;
    let mut waiting = false;

    loop {
        let why = match ask(&client, home, record.as_ref(), stop).await {
            Asked::Running { line, pid } => {
                console.say(&match pid {
                    Some(pid) => format!("Already running on this home (pid {pid})."),
                    None => "Already running on this home.".to_owned(),
                });
                console.say(&line);
                return HandedOver::Ended(ExitCode::SUCCESS);
            }
            Asked::Stopping => "is stopping",
            Asked::Silent => "has not answered",
        };

        if stop.is_cancelled() {
            return HandedOver::Ended(ExitCode::FAILURE);
        }

        if Instant::now() >= deadline {
            console.warn(&format!(
                "Another daemon holds this home but {why}, still; run this again once it has \
                 started or stopped."
            ));
            return HandedOver::Ended(ExitCode::FAILURE);
        }

        if !waiting {
            waiting = true;
            console.warn(&format!(
                "Another daemon holds this home but {why}; waiting for it."
            ));
        }

        tokio::select! {
            biased;
            () = stop.cancelled() => return HandedOver::Ended(ExitCode::FAILURE),
            () = tokio::time::sleep(RETRY) => {}
        }

        match Claim::take(home) {
            Ok(ClaimOutcome::Claimed(claim)) => return HandedOver::Claimed(claim),
            Ok(ClaimOutcome::Held { record: held }) => record = held,
            Err(error) => return HandedOver::Ended(failed(console, &error)),
        }
    }
}

async fn ask(
    client: &reqwest::Client,
    home: &Home,
    record: Option<&DaemonRecord>,
    stop: &CancellationToken,
) -> Asked {
    let Some(record) = record else {
        return Asked::Silent;
    };
    let health = async {
        let response = client
            .get(format!("http://127.0.0.1:{}/api/health", record.port))
            .bearer_auth(record.token.as_str())
            .timeout(PROBE)
            .send()
            .await?;
        let status = response.status();

        response.bytes().await.map(|body| (status, body))
    };
    let answered = tokio::select! {
        biased;
        () = stop.cancelled() => return Asked::Silent,
        answered = health => answered,
    };

    match answered {
        Ok((status, _)) if status.as_u16() == 503 => Asked::Stopping,
        Ok((status, body)) if status.is_success() => {
            let served = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|health| Some(health.get("homeRoot")?.as_str()?.to_owned()));

            if served == Some(home.root().display().to_string()) {
                Asked::Running {
                    line: address_line(record.port, &record.token),
                    pid: record.running.as_ref().map(|run| run.pid),
                }
            } else {
                Asked::Silent
            }
        }
        _ => Asked::Silent,
    }
}
