//! Drives the real binary: MCP over stdio and the background service.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use apply_nook_core::generation::JobState;
use apply_nook_core::mcp::{ClientKind, Scope, ServiceState};
use apply_nook_core::Store;
use serde_json::{json, Value};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: i64,
}

impl Client {
    fn start(dir: &std::path::Path, token: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_apply-nook-mcp"))
            .args(["stdio", "--token", token])
            .env("APPLY_NOOK_DATA_DIR", dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut c = Client { child, input, output, next: 0 };
        let init = c.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        );
        assert!(init["result"]["serverInfo"].is_object(), "{init}");
        c.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        c
    }

    fn send(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0, "server closed");
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"] == id {
                return v;
            }
        }
    }

    fn call(&mut self, tool: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": args}))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn tools_follow_the_granted_permissions() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("apply-nook.db")).unwrap();
    let new = store.create_connection(ClientKind::ClaudeCode, "Claude Code").unwrap();
    let mut c = Client::start(dir.path(), &new.token);

    // Opening the client is enough for the desktop to see the connection.
    let seen = (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        store.get_connection(&new.connection.id).unwrap().last_seen_at.is_some()
    });
    assert!(seen);

    let tools = c.request("tools/list", json!({}));
    let names = tools["result"]["tools"].as_array().unwrap();
    assert_eq!(names.len(), 16, "{names:?}");

    // A new connection has every permission; the person can take them away at any time.
    let allowed = c.call("list_applications", json!({}));
    assert_ne!(allowed["result"]["isError"], true, "{allowed}");
    store.set_scopes(&new.connection.id, &[]).unwrap();
    let denied = c.call("list_applications", json!({}));
    assert_eq!(denied["result"]["isError"], true, "{denied}");

    // Permissions apply to the session that is already open.
    store.set_scopes(&new.connection.id, &[Scope::ReadApplications, Scope::EditApplications]).unwrap();
    let created = c.call("create_application", json!({"idempotency_key": "k1", "title": "Dev Rust", "company": "Ferrugem"}));
    assert_ne!(created["result"]["isError"], true, "{created}");
    let repeated = c.call("create_application", json!({"idempotency_key": "k1", "title": "Dev Rust", "company": "Ferrugem"}));
    assert_ne!(repeated["result"]["isError"], true, "{repeated}");
    assert_eq!(store.list_applications(&Default::default()).unwrap().rows.len(), 1);
    let listed = c.call("list_applications", json!({}));
    assert!(listed.to_string().contains("Ferrugem"), "{listed}");

    store.revoke_connection(&new.connection.id).unwrap();
    let revoked = c.call("list_applications", json!({}));
    assert!(revoked["result"]["isError"] == true || revoked["error"].is_object(), "{revoked}");
    assert!(!revoked.to_string().contains("Ferrugem"));
}

/// With `APPLY_NOOK_PDF_BIN` pointing to the real helper, the service also renders a queued PDF.
#[cfg(unix)]
#[test]
fn service_works_the_queue_and_leaves_when_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("apply-nook.db")).unwrap();
    let helper = std::env::var("APPLY_NOOK_PDF_BIN").ok();
    let job = helper.as_ref().map(|_| {
        let demo = apply_nook_core::demo::seed_demo(&store, store.clock()).unwrap();
        let rota = demo.rota_application_id.unwrap();
        let revision = store.current_revision(&rota).unwrap().unwrap();
        store.disable_service().unwrap();
        store.set_service_state(ServiceState::Installing, None).unwrap();
        store.request_generation(&revision.id, None).unwrap()
    });
    let before = store.service_status().unwrap().heartbeat_at;
    let mut child = Command::new(env!("CARGO_BIN_EXE_apply-nook-mcp"))
        .arg("service")
        .env("APPLY_NOOK_DATA_DIR", dir.path())
        .env("APPLY_NOOK_PDF_BIN", helper.as_deref().unwrap_or("/bin/true"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let wait = |f: &mut dyn FnMut() -> bool| {
        (0..150).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            f()
        })
    };
    assert!(wait(&mut || store.service_status().unwrap().heartbeat_at > before));
    if let Some(job) = job {
        assert!(wait(&mut || store.get_job(&job.id).unwrap().state == JobState::Done));
    }
    store.disable_service().unwrap();
    assert!(wait(&mut || child.try_wait().unwrap().is_some()));
    assert_eq!(store.service_status().unwrap().state, ServiceState::Disabled);
}
