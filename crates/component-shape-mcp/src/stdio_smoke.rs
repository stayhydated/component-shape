use std::{
    io::{BufRead as _, BufReader, Write as _},
    process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use thiserror::Error;

use crate::MCP_PROTOCOL_VERSION;

const DEFAULT_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// Error returned by the newline-delimited JSON-RPC stdio smoke client.
#[derive(Debug, Error)]
pub enum McpStdioSmokeError {
    #[error("failed to spawn MCP stdio server: {source}")]
    Spawn {
        #[source]
        source: std::io::Error,
    },
    #[error("spawned MCP stdio server has no {0}")]
    MissingPipe(&'static str),
    #[error("failed to write MCP request: {source}")]
    Write {
        #[source]
        source: std::io::Error,
    },
    #[error("failed to flush MCP request: {source}")]
    Flush {
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read MCP response: {source}")]
    Read {
        #[source]
        source: std::io::Error,
    },
    #[error("MCP stdio server closed stdout before responding to `{method}`{status}{stderr}")]
    Eof {
        method: String,
        status: ProcessStatus,
        stderr: StderrSnapshot,
    },
    #[error("MCP stdio server returned invalid JSON for `{method}`: {source}; line: {line}")]
    InvalidJson {
        method: String,
        line: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("MCP stdio server returned JSON-RPC error for `{method}`: {error}")]
    Rpc { method: String, error: Value },
    #[error("MCP stdio server response for `{method}` did not contain `result`: {response}")]
    MissingResult { method: String, response: Value },
    #[error(
        "MCP stdio server response for `{method}` did not contain the expected id `{id}`: {response}"
    )]
    UnexpectedResponse {
        method: String,
        id: u64,
        response: Value,
    },
    #[error("failed to wait for MCP stdio server shutdown: {source}")]
    Wait {
        #[source]
        source: std::io::Error,
    },
    #[error("failed to kill MCP stdio server after shutdown timeout: {source}")]
    Kill {
        #[source]
        source: std::io::Error,
    },
}

/// Process status attached to stdio smoke failures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessStatus(Option<String>);

impl ProcessStatus {
    fn running() -> Self {
        Self(None)
    }

    fn exited(status: ExitStatus) -> Self {
        Self(Some(status.to_string()))
    }
}

impl std::fmt::Display for ProcessStatus {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(status) => write!(formatter, " (process status: {status})"),
            None => Ok(()),
        }
    }
}

/// Captured stderr attached to stdio smoke failures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StderrSnapshot(String);

impl StderrSnapshot {
    fn empty() -> Self {
        Self(String::new())
    }

    fn from_stderr(stderr: &Arc<Mutex<Vec<u8>>>) -> Self {
        Self(
            stderr
                .lock()
                .map(|stderr| String::from_utf8_lossy(&stderr).into_owned())
                .unwrap_or_else(|error| format!("stderr capture lock failed: {error}")),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for StderrSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.trim().is_empty() {
            return Ok(());
        }
        write!(formatter, "\nstderr:\n{}", self.0.trim_end())
    }
}

/// Minimal newline-delimited JSON-RPC MCP client for subprocess smoke tests.
///
/// This intentionally exposes raw JSON protocol results so application-level
/// smoke flows can assert the same field names seen by external MCP clients.
pub struct McpStdioSmokeClient {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    stderr: Arc<Mutex<Vec<u8>>>,
    next_request_id: u64,
}

impl McpStdioSmokeClient {
    /// Spawn an MCP stdio server process and connect to its stdin/stdout.
    pub fn spawn(command: &mut Command) -> Result<Self, McpStdioSmokeError> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| McpStdioSmokeError::Spawn { source })?;

        let stdin = child
            .stdin
            .take()
            .ok_or(McpStdioSmokeError::MissingPipe("stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or(McpStdioSmokeError::MissingPipe("stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or(McpStdioSmokeError::MissingPipe("stderr"))?;
        let stderr = capture_stderr(stderr);

        Ok(Self {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            stderr,
            next_request_id: 1,
        })
    }

    /// Discover the server's MCP 2026-07-28 capabilities and identity.
    pub fn discover(&mut self) -> Result<Value, McpStdioSmokeError> {
        self.request("server/discover", json!({}))
    }

    /// Call `tools/list`.
    pub fn list_tools(&mut self) -> Result<Value, McpStdioSmokeError> {
        self.request("tools/list", json!({}))
    }

    /// Call `resources/list`.
    pub fn list_resources(&mut self) -> Result<Value, McpStdioSmokeError> {
        self.request("resources/list", json!({}))
    }

    /// Call `resources/templates/list`.
    pub fn list_resource_templates(&mut self) -> Result<Value, McpStdioSmokeError> {
        self.request("resources/templates/list", json!({}))
    }

    /// Call `resources/read` for one concrete URI.
    pub fn read_resource(&mut self, uri: &str) -> Result<Value, McpStdioSmokeError> {
        self.request("resources/read", json!({ "uri": uri }))
    }

    /// Call `tools/call` for one tool with JSON object arguments.
    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, McpStdioSmokeError> {
        self.request(
            "tools/call",
            json!({
                "name": name,
                "arguments": arguments,
            }),
        )
    }

    /// Send a raw JSON-RPC request and return the response `result`.
    ///
    /// The client keeps caller-supplied `_meta` entries and sets its own
    /// protocol version, client identity and capabilities.
    pub fn request(
        &mut self,
        method: &str,
        mut params: Value,
    ) -> Result<Value, McpStdioSmokeError> {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        if let Some(params) = params.as_object_mut() {
            let mut meta = match params.remove("_meta") {
                Some(Value::Object(meta)) => meta,
                _ => Default::default(),
            };
            meta.insert(
                "io.modelcontextprotocol/protocolVersion".into(),
                json!(MCP_PROTOCOL_VERSION),
            );
            meta.insert(
                "io.modelcontextprotocol/clientCapabilities".into(),
                json!({}),
            );
            meta.insert(
                "io.modelcontextprotocol/clientInfo".into(),
                json!({
                    "name": "component-shape-mcp-stdio-smoke",
                    "version": env!("CARGO_PKG_VERSION"),
                }),
            );
            params.insert("_meta".into(), Value::Object(meta));
        }
        self.write_message(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))?;
        self.read_response(method, id)
    }

    /// Close stdin, wait briefly for the server, and kill it if it remains alive.
    pub fn shutdown(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<ExitStatus>, McpStdioSmokeError> {
        self.stdin.take();
        let started = Instant::now();
        loop {
            match self
                .child
                .try_wait()
                .map_err(|source| McpStdioSmokeError::Wait { source })?
            {
                Some(status) => return Ok(Some(status)),
                None if started.elapsed() >= timeout => {
                    self.child
                        .kill()
                        .map_err(|source| McpStdioSmokeError::Kill { source })?;
                    return self
                        .child
                        .wait()
                        .map(Some)
                        .map_err(|source| McpStdioSmokeError::Wait { source });
                },
                None => thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    /// Return currently captured stderr, including output from a running server.
    /// Invalid or incomplete UTF-8 is shown with replacement characters.
    pub fn stderr(&self) -> StderrSnapshot {
        StderrSnapshot::from_stderr(&self.stderr)
    }

    fn write_message(&mut self, message: Value) -> Result<(), McpStdioSmokeError> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or(McpStdioSmokeError::MissingPipe("stdin"))?;
        serde_json::to_writer(&mut *stdin, &message).map_err(|source| {
            McpStdioSmokeError::Write {
                source: std::io::Error::other(source),
            }
        })?;
        stdin
            .write_all(b"\n")
            .map_err(|source| McpStdioSmokeError::Write { source })?;
        stdin
            .flush()
            .map_err(|source| McpStdioSmokeError::Flush { source })
    }

    fn read_response(&mut self, method: &str, id: u64) -> Result<Value, McpStdioSmokeError> {
        let method = method.to_string();
        loop {
            let mut line = String::new();
            let read = self
                .stdout
                .read_line(&mut line)
                .map_err(|source| McpStdioSmokeError::Read { source })?;
            if read == 0 {
                let status = match self.child.try_wait() {
                    Ok(Some(status)) => ProcessStatus::exited(status),
                    Ok(None) | Err(_) => ProcessStatus::running(),
                };
                return Err(McpStdioSmokeError::Eof {
                    method,
                    status,
                    stderr: self.stderr(),
                });
            }

            let response = serde_json::from_str::<Value>(&line).map_err(|source| {
                McpStdioSmokeError::InvalidJson {
                    method: method.clone(),
                    line: line.trim_end().to_string(),
                    source,
                }
            })?;

            if response.get("id").and_then(Value::as_u64) != Some(id) {
                if response.get("id").is_none() {
                    continue;
                }
                return Err(McpStdioSmokeError::UnexpectedResponse {
                    method,
                    id,
                    response,
                });
            }

            if let Some(error) = response.get("error") {
                return Err(McpStdioSmokeError::Rpc {
                    method,
                    error: error.clone(),
                });
            }

            return response
                .get("result")
                .cloned()
                .ok_or(McpStdioSmokeError::MissingResult { method, response });
        }
    }
}

impl Drop for McpStdioSmokeClient {
    fn drop(&mut self) {
        let _ = self.shutdown(DEFAULT_SHUTDOWN_TIMEOUT);
    }
}

/// Return a tool call's protocol-level `structuredContent`, if present.
pub fn tool_call_structured_content(result: &Value) -> Option<&Value> {
    result
        .get("structuredContent")
        .or_else(|| result.get("structured_content"))
}

fn capture_stderr(mut stderr: impl std::io::Read + Send + 'static) -> Arc<Mutex<Vec<u8>>> {
    let output = Arc::new(Mutex::new(Vec::new()));
    let output_for_thread = Arc::clone(&output);
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        loop {
            match stderr.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    let Ok(mut output) = output_for_thread.lock() else {
                        break;
                    };
                    output.extend_from_slice(&buffer[..count]);
                },
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
    output
}

impl Default for StderrSnapshot {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::{process::Command, time::Duration};

    use serde_json::json;

    use super::{
        McpStdioSmokeClient, McpStdioSmokeError, ProcessStatus, StderrSnapshot,
        tool_call_structured_content,
    };

    fn spawn_shell(script: &str) -> McpStdioSmokeClient {
        McpStdioSmokeClient::spawn(Command::new("sh").arg("-c").arg(script))
            .expect("shell smoke server should spawn")
    }

    #[test]
    fn stdio_client_exercises_the_public_protocol_helpers() {
        let mut client = spawn_shell(
            r#"
read discover
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"resultType":"complete","supportedVersions":["2026-07-28"],"capabilities":{},"ttlMs":0,"cacheScope":"private","_meta":{"io.modelcontextprotocol/serverInfo":{"name":"example","version":"0.0.0"}}}}'
read tools
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"resultType":"complete","tools":[],"ttlMs":0,"cacheScope":"private"}}'
read resources
printf '%s\n' '{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete","resources":[],"ttlMs":0,"cacheScope":"private"}}'
read templates
printf '%s\n' '{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","resourceTemplates":[],"ttlMs":0,"cacheScope":"private"}}'
read resource
printf '%s\n' '{"jsonrpc":"2.0","id":5,"result":{"resultType":"complete","contents":[],"ttlMs":0,"cacheScope":"private"}}'
read tool
printf '%s\n' '{"jsonrpc":"2.0","id":6,"result":{"resultType":"complete","structuredContent":{"ok":true}}}'
"#,
        );

        assert_eq!(
            client.discover().expect("discovery should succeed"),
            json!({
                "resultType": "complete",
                "supportedVersions": ["2026-07-28"],
                "capabilities": {},
                "ttlMs": 0,
                "cacheScope": "private",
                "_meta": {
                    "io.modelcontextprotocol/serverInfo": {
                        "name": "example",
                        "version": "0.0.0"
                    }
                }
            })
        );
        assert_eq!(
            client.list_tools().expect("tools/list should succeed"),
            json!({
                "resultType": "complete",
                "tools": [],
                "ttlMs": 0,
                "cacheScope": "private"
            })
        );
        assert_eq!(
            client
                .list_resources()
                .expect("resources/list should succeed"),
            json!({
                "resultType": "complete",
                "resources": [],
                "ttlMs": 0,
                "cacheScope": "private"
            })
        );
        assert_eq!(
            client
                .list_resource_templates()
                .expect("resources/templates/list should succeed"),
            json!({
                "resultType": "complete",
                "resourceTemplates": [],
                "ttlMs": 0,
                "cacheScope": "private"
            })
        );
        assert_eq!(
            client
                .read_resource("shape://example")
                .expect("resources/read should succeed"),
            json!({
                "resultType": "complete",
                "contents": [],
                "ttlMs": 0,
                "cacheScope": "private"
            })
        );
        let result = client
            .call_tool("shape_example", json!({ "value": 1 }))
            .expect("tools/call should succeed");
        assert_eq!(
            tool_call_structured_content(&result),
            Some(&json!({ "ok": true }))
        );
        assert!(
            client
                .shutdown(Duration::from_secs(1))
                .expect("server should shut down")
                .is_some()
        );
    }

    #[test]
    fn response_reader_skips_notifications_and_reports_protocol_errors() {
        let cases = [
            (
                "read request; printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"method\":\"notice\"}' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":7}'",
                None,
            ),
            (
                "read request; printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":7}'",
                Some("expected id `1`"),
            ),
            (
                "read request; printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-1}}'",
                Some("JSON-RPC error"),
            ),
            (
                "read request; printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1}'",
                Some("did not contain `result`"),
            ),
            (
                "read request; printf '%s\\n' 'not-json'",
                Some("invalid JSON"),
            ),
        ];

        for (script, expected_error) in cases {
            let mut client = spawn_shell(script);
            let result = client.request("example", json!({}));
            match expected_error {
                Some(expected_error) => assert!(
                    result
                        .expect_err("response should fail")
                        .to_string()
                        .contains(expected_error),
                    "expected error containing `{expected_error}`"
                ),
                None => assert_eq!(result.expect("response should succeed"), json!(7)),
            }
        }
    }

    #[test]
    fn client_reports_spawn_eof_and_closed_stdin_failures() {
        let spawn_error =
            match McpStdioSmokeClient::spawn(&mut Command::new("/definitely/not/a/program")) {
                Ok(_) => panic!("invalid executable should fail"),
                Err(error) => error,
            };
        assert!(matches!(spawn_error, McpStdioSmokeError::Spawn { .. }));

        let mut exited = spawn_shell("read request; printf 'server detail\\n' >&2");
        let eof = exited
            .request("exited", json!({}))
            .expect_err("closed stdout should fail");
        assert!(matches!(eof, McpStdioSmokeError::Eof { .. }));
        assert!(eof.to_string().contains("closed stdout"));

        let mut closed = spawn_shell("read ignored");
        closed
            .shutdown(Duration::from_secs(1))
            .expect("server should shut down when stdin closes");
        assert!(matches!(
            closed.request("example", json!({})),
            Err(McpStdioSmokeError::MissingPipe("stdin"))
        ));
    }

    #[test]
    fn requests_keep_caller_metadata_and_supply_client_identity() {
        let mut client = spawn_shell(
            r#"read -r request; printf '{"jsonrpc":"2.0","id":1,"result":%s}\n' "$request""#,
        );
        let request = client
            .request(
                "echo",
                json!({"_meta": {
                    "example.org/locale": "en",
                    "io.modelcontextprotocol/protocolVersion": "old"
                }}),
            )
            .unwrap();
        let meta = &request["params"]["_meta"];
        assert_eq!(meta["example.org/locale"], "en");
        assert_eq!(
            meta["io.modelcontextprotocol/protocolVersion"],
            crate::MCP_PROTOCOL_VERSION
        );
        assert_eq!(
            meta["io.modelcontextprotocol/clientInfo"]["name"],
            "component-shape-mcp-stdio-smoke"
        );
    }

    #[test]
    fn stderr_includes_diagnostics_while_the_server_is_running() {
        let mut client = spawn_shell(
            r#"
read request
printf 'server detail' >&2
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{}}'
read next
"#,
        );
        client.discover().unwrap();
        let start = std::time::Instant::now();
        while client.stderr().as_str() != "server detail" {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "missing live stderr"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn shutdown_accepts_timeouts_larger_than_an_instant_can_hold() {
        let mut client = spawn_shell("cat >/dev/null");
        assert!(client.shutdown(Duration::MAX).unwrap().unwrap().success());
    }

    #[test]
    fn shutdown_kills_a_server_that_does_not_exit_after_stdin_closes() {
        let mut client = spawn_shell("while :; do :; done");
        let status = client
            .shutdown(Duration::ZERO)
            .expect("timed-out server should be killed")
            .expect("killed server should return a status");

        assert!(!status.success());
    }

    #[test]
    fn diagnostics_format_status_stderr_and_structured_content() {
        assert_eq!(ProcessStatus::running().to_string(), "");
        assert_eq!(StderrSnapshot::default().to_string(), "");

        let stderr = StderrSnapshot(" detail \n".to_string());
        assert_eq!(stderr.as_str(), " detail \n");
        assert_eq!(stderr.to_string(), "\nstderr:\n detail");

        assert_eq!(
            tool_call_structured_content(&json!({ "structured_content": 3 })),
            Some(&json!(3))
        );
        assert_eq!(tool_call_structured_content(&json!({})), None);
    }
}
