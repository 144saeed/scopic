//! `/__scop/ws`: the dev protocol (§4.7, §10.7) for one connected shell.

use crate::live::{Event, Live, Snapshot};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use scopic_ir::{ClientMsg, IR_VERSION, PortId, ServerMsg};
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

/// Serve one client until it disconnects.
pub async fn client(mut socket: WebSocket, live: Arc<Live>) {
    let mut events = live.events.subscribe();
    let mut subscribed: BTreeSet<PortId> = BTreeSet::new();
    loop {
        tokio::select! {
            incoming = socket.recv() => {
                let Some(Ok(msg)) = incoming else { return };
                let Message::Text(text) = msg else { continue };
                let Ok(msg) = serde_json::from_str::<ClientMsg>(&text) else {
                    continue; // unknown or malformed: ignore (forward compatibility)
                };
                if handle(&mut socket, &live, &mut subscribed, msg).await.is_err() {
                    return;
                }
            }
            event = events.recv() => {
                let sent = match event {
                    Ok(event) => forward(&mut socket, &subscribed, event).await,
                    // Missed updates: resend the current state.
                    Err(RecvError::Lagged(_)) => {
                        let snap = live.snapshot();
                        let all: Vec<PortId> = subscribed.iter().cloned().collect();
                        send_update(&mut socket, &snap, &all, &[], &subscribed).await
                    }
                    Err(RecvError::Closed) => return,
                };
                if sent.is_err() {
                    return;
                }
            }
        }
    }
}

async fn handle(
    socket: &mut WebSocket,
    live: &Arc<Live>,
    subscribed: &mut BTreeSet<PortId>,
    msg: ClientMsg,
) -> Result<(), axum::Error> {
    match msg {
        ClientMsg::Hello { .. } => {
            send(
                socket,
                &ServerMsg::Hello {
                    ir_version: IR_VERSION.to_owned(),
                    server_version: env!("CARGO_PKG_VERSION").to_owned(),
                    session: live.session.clone(),
                },
            )
            .await?;
            let snap = live.snapshot();
            send_update(socket, &snap, &[], &[], &BTreeSet::new()).await
        }
        ClientMsg::Subscribe { ports } => {
            let next: BTreeSet<PortId> = ports.into_iter().collect();
            let added: Vec<PortId> = next.difference(subscribed).cloned().collect();
            *subscribed = next;
            let snap = live.snapshot();
            for id in added {
                if let Some(port) = snap.output.ports.get(&id) {
                    send(
                        socket,
                        &ServerMsg::PortUpdated {
                            rev: snap.rev,
                            port: Box::new(port.clone()),
                        },
                    )
                    .await?;
                }
            }
            Ok(())
        }
        ClientMsg::Ack { keys } => {
            let (ok, message) = match live.write_lock(keys.clone()).await {
                Ok(true) => (true, None),
                Ok(false) => (true, Some("already up to date".to_owned())),
                Err(e) => (false, Some(e)),
            };
            send(socket, &ServerMsg::AckResult { keys, ok, message }).await
        }
        ClientMsg::OpenInEditor { origin, file, line } => {
            let host = Arc::clone(&live.host);
            let opened =
                tokio::task::spawn_blocking(move || host.open_in_editor(origin, &file, line)).await;
            match opened {
                Ok(Ok(())) => {}
                Ok(Err(e)) => eprintln!("scopic: open in editor: {e}"),
                Err(e) => eprintln!("scopic: open in editor: {e}"),
            }
            Ok(())
        }
    }
}

async fn forward(
    socket: &mut WebSocket,
    subscribed: &BTreeSet<PortId>,
    event: Event,
) -> Result<(), axum::Error> {
    match event {
        Event::Compiling { rev } => send(socket, &ServerMsg::Compiling { rev }).await,
        Event::Fatal { rev, diagnostic } => {
            send(socket, &ServerMsg::Fatal { rev, diagnostic }).await
        }
        Event::Updated {
            snapshot,
            changed,
            removed,
        } => send_update(socket, &snapshot, &changed, &removed, subscribed).await,
    }
}

/// `MapUpdated`, then `PortUpdated` for `changed ∩ subscribed`.
async fn send_update(
    socket: &mut WebSocket,
    snap: &Snapshot,
    changed: &[PortId],
    removed: &[PortId],
    subscribed: &BTreeSet<PortId>,
) -> Result<(), axum::Error> {
    send(
        socket,
        &ServerMsg::MapUpdated {
            rev: snap.rev,
            manifest: Box::new(snap.output.manifest.clone()),
            changed: changed.to_vec(),
            removed: removed.to_vec(),
        },
    )
    .await?;
    for id in changed.iter().filter(|id| subscribed.contains(*id)) {
        if let Some(port) = snap.output.ports.get(id) {
            send(
                socket,
                &ServerMsg::PortUpdated {
                    rev: snap.rev,
                    port: Box::new(port.clone()),
                },
            )
            .await?;
        }
    }
    Ok(())
}

async fn send(socket: &mut WebSocket, msg: &ServerMsg) -> Result<(), axum::Error> {
    let text = serde_json::to_string(msg).map_err(axum::Error::new)?;
    socket.send(Message::Text(Utf8Bytes::from(text))).await
}
