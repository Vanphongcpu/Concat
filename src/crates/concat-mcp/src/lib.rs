// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Concat for AI agents: a Model Context Protocol server over standard
//! input and output, shipped inside the app as `concat --mcp`.
//!
//! It is a thin adapter, and deliberately so. Every tool is a
//! [`concat_api::Request`] - a method of the API, or one of its edit
//! commands - and its argument schema is cut out of the schema `schemars`
//! generates from those types ([`schema`]), so an edit means here exactly
//! what it means in the window and over JSON-RPC, and a field
//! added to a command reaches agents on the next build with nothing
//! written for it here. What this crate owns is the protocol
//! ([`protocol`]), the choice of tools and what an agent is told about
//! them ([`tools`]), a compact reading of a project for an agent's context
//! ([`summary`]), and where requests go ([`backend`]): the window's own
//! server when the Automation page has it on, or an API in this process
//! when it does not.

pub mod backend;
pub mod protocol;
pub mod schema;
pub mod summary;
pub mod tools;

pub use backend::{Backend, Headless, Mode, Window};
pub use tools::{Context, Outcome, Tools};

/// Serves MCP on standard input and output until the client closes its
/// end, through the backend `mode` picks. Logs to standard error, which
/// MCP clients show as the server's log; standard output carries nothing
/// but protocol.
pub fn run(mode: Mode) -> Result<(), String> {
    let backend = backend::open(mode)?;
    eprintln!("concat mcp: serving through {}", backend.describe());
    protocol::serve(
        std::io::BufReader::new(std::io::stdin()),
        std::io::stdout(),
        backend,
    );
    Ok(())
}

/// Serves `tools` and nothing else on standard input and output, with no
/// project opened behind them: they are what they do.
pub fn run_tools(tools: Box<dyn Tools>) {
    struct None;
    impl Backend for None {
        fn call(
            &mut self,
            _request: concat_api::Request,
        ) -> Result<serde_json::Value, concat_api::ApiError> {
            unreachable!("these tools ask nothing of the API")
        }

        fn describe(&self) -> serde_json::Value {
            serde_json::json!({ "mode": "none" })
        }
    }
    protocol::serve_tools(
        std::io::BufReader::new(std::io::stdin()),
        std::io::stdout(),
        Box::new(None),
        tools,
    );
}
