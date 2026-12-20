//! Dev protocol (§4.7): `WebSocket` messages between `scopic serve` and the shell.
//! Dev only — never part of a bundle.

use crate::manifest::MapIR;
use crate::port::{DiagnosticIR, PortIR, SpanOriginIR};
use crate::primitives::{AnchorKey, Hash128, PortId, RelPath};
use serde::{Deserialize, Serialize};

/// Server → shell.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Hello {
        ir_version: String,
        server_version: String,
        // Random per server run (a plain comment: ts-rs would emit trailing spaces).
        session: String,
    },
    MapUpdated {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        manifest: Box<MapIR>,
        changed: Vec<PortId>,
        removed: Vec<PortId>,
    },
    /// Only for Ports the client subscribed to.
    PortUpdated {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        port: Box<PortIR>,
    },
    /// Progress hint (spinner).
    Compiling {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// The last good map stays; the shell shows a dismissible banner.
    Fatal {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        diagnostic: Box<DiagnosticIR>,
    },
    /// The embedded shell changed (ScOpic development only).
    ShellReload,
    AckResult {
        keys: Vec<AnchorKey>,
        ok: bool,
        message: Option<String>,
    },
}

/// Shell → server.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        shell_ir_version: String,
        have_manifest: Option<Hash128>,
    },
    /// Current + prefetched Ports.
    Subscribe { ports: Vec<PortId> },
    /// "Mark reviewed" (§7.7).
    Ack { keys: Vec<AnchorKey> },
    OpenInEditor {
        origin: SpanOriginIR,
        file: RelPath,
        line: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_tagged_snake_case() {
        let msg: ClientMsg =
            serde_json::from_str(r#"{"type":"subscribe","ports":["a","b"]}"#).expect("parse");
        assert_eq!(
            msg,
            ClientMsg::Subscribe {
                ports: vec!["a".to_owned(), "b".to_owned()]
            }
        );
        let out = serde_json::to_string(&ServerMsg::Compiling { rev: 3 }).expect("json");
        assert_eq!(out, r#"{"type":"compiling","rev":3}"#);
        assert_eq!(
            serde_json::to_string(&ServerMsg::ShellReload).expect("json"),
            r#"{"type":"shell_reload"}"#
        );
    }
}
