//! recguest — a QEMU guest agent in Rust, replacing the upstream
//! qemu-guest-agent in LevitateOS, EmberOS and AcornOS guests.
//!
//! Protocol: one JSON object per line over the virtio-serial port, QMP
//! style (`{"execute": ..., "arguments": {...}}` in, `{"return": ...}` /
//! `{"error": {...}}` out), per the QEMU Guest Agent Protocol Reference.
//! A `0xFF` byte from the client flushes any partially read input;
//! `guest-sync-delimited` answers with a leading `0xFF` sentinel.
//!
//! Allowlist (anything else is refused): guest-ping, guest-sync,
//! guest-sync-delimited, guest-info, guest-shutdown. There is no
//! guest-exec, no filesystem freeze, no host-command execution.
//! Outside a VM (no port), exit cleanly.

use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;

const DEFAULT_PORT: &str = "/dev/virtio-ports/org.qemu.guest_agent.0";
const MAX_LINE_BYTES: usize = 65536;
const BUFFER_SHRINK_THRESHOLD: usize = 4096;
const BUFFER_BASE_CAP: usize = 256;
const COMMANDS: &[&str] = &[
    "guest-ping",
    "guest-sync",
    "guest-sync-delimited",
    "guest-info",
    "guest-shutdown",
];

enum Port {
    File(std::fs::File),
    Unix(UnixStream),
}

impl Read for Port {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Port::File(f) => f.read(buf),
            Port::Unix(s) => s.read(buf),
        }
    }
}

impl Write for Port {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Port::File(f) => f.write(buf),
            Port::Unix(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Port::File(f) => f.flush(),
            Port::Unix(s) => s.flush(),
        }
    }
}

/// Open the port: a socket path connects, anything else opens read/write.
fn open_port(path: &str) -> std::io::Result<Port> {
    use std::os::unix::fs::FileTypeExt;
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.file_type().is_socket() {
            return UnixStream::connect(path).map(Port::Unix);
        }
    }
    if let Ok(stream) = UnixStream::connect(path) {
        return Ok(Port::Unix(stream));
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(path)?;
    Ok(Port::File(file))
}

fn reply_ok(value: serde_json::Value) -> String {
    serde_json::json!({ "return": value }).to_string()
}

fn reply_err(class: &str, desc: &str) -> String {
    serde_json::json!({ "error": { "class": class, "desc": desc } }).to_string()
}

/// One response: JSON text, whether it needs the raw 0xFF sentinel
/// prefix (guest-sync-delimited), and whether to power off instead of
/// answering (guest-shutdown sends no answer on success).
struct Response {
    body: String,
    delimited: bool,
    shutdown: bool,
}

/// Handle one request line.
fn handle(line: &str) -> Response {
    let plain = |body: String| Response {
        body,
        delimited: false,
        shutdown: false,
    };
    let req: serde_json::Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return plain(reply_err("InvalidParameter", &format!("invalid JSON: {e}"))),
    };
    let Some(execute) = req.get("execute").and_then(|v| v.as_str()) else {
        return plain(reply_err("InvalidParameter", "missing \"execute\""));
    };
    let args = req.get("arguments").cloned().unwrap_or(serde_json::Value::Null);
    match execute {
        "guest-ping" => plain(reply_ok(serde_json::json!({}))),
        "guest-sync" | "guest-sync-delimited" => {
            let Some(id) = args.get("id").and_then(|v| v.as_i64()) else {
                return plain(reply_err(
                    "InvalidParameter",
                    "guest-sync needs an integer \"id\"",
                ));
            };
            Response {
                body: reply_ok(serde_json::Value::from(id)),
                delimited: execute == "guest-sync-delimited",
                shutdown: false,
            }
        }
        "guest-info" => plain(reply_ok(serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "supported_commands": COMMANDS.iter().map(|name| serde_json::json!({
                "name": name, "enabled": true, "success-response": *name != "guest-shutdown"
            })).collect::<Vec<_>>(),
        }))),
        "guest-shutdown" => {
            let mode = match args.get("mode") {
                None => "powerdown",
                Some(v) => match v.as_str() {
                    Some(s) => s,
                    None => {
                        return plain(reply_err(
                            "InvalidParameter",
                            "guest-shutdown \"mode\" must be a string",
                        ));
                    }
                },
            };
            match mode {
                // v1 powers off; a guest "reboot" mode is not offered.
                "powerdown" | "halt" => Response {
                    body: String::new(),
                    delimited: false,
                    shutdown: true,
                },
                other => plain(reply_err(
                    "InvalidParameter",
                    &format!("unknown shutdown mode {other:?}"),
                )),
            }
        }
        other => plain(reply_err("CommandNotFound", &format!("unknown command {other:?}"))),
    }
}

fn poweroff_program() -> &'static str {
    for candidate in ["/sbin/poweroff", "/usr/sbin/poweroff"] {
        if std::path::Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "poweroff"
}

/// Run the system's own `poweroff`, which stops the services before it cuts
/// the power. systemd and `rec-power` (AcornOS) return before that is done.
fn poweroff() -> Result<(), String> {
    match std::process::Command::new(poweroff_program()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("poweroff ended with {status}")),
        Err(e) => Err(format!("cannot run poweroff: {e}")),
    }
}

fn send(port: &mut Port, out: &mut Vec<u8>, delimited: bool, body: &str) -> std::io::Result<bool> {
    out.clear();
    if delimited {
        out.push(0xFF);
    }
    out.extend_from_slice(body.as_bytes());
    out.push(b'\n');
    match port.write_all(out).and_then(|()| port.flush()) {
        Ok(()) => Ok(true),
        Err(e)
            if matches!(port, Port::File(_))
                && matches!(
                    e.kind(),
                    std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::WouldBlock
                ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

fn clear_line_buf(buffer: &mut Vec<u8>) {
    buffer.clear();
    if buffer.capacity() > BUFFER_SHRINK_THRESHOLD {
        buffer.shrink_to(BUFFER_BASE_CAP);
    }
}

fn serve(port: &mut Port, dry_run_shutdown: bool) -> std::io::Result<()> {
    let mut buffer: Vec<u8> = Vec::with_capacity(BUFFER_BASE_CAP);
    let mut too_long = false;
    let mut out: Vec<u8> = Vec::with_capacity(256);
    let mut chunk = [0u8; 4096];
    loop {
        let n = match port.read(&mut chunk) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if n == 0 {
            // The virtio port reads 0 bytes while no host program is connected,
            // and a write then waits until one is. A socket reads 0 at its end.
            if matches!(port, Port::File(_)) {
                clear_line_buf(&mut buffer);
                too_long = false;
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            }
            return Ok(());
        }
        for &byte in &chunk[..n] {
            if byte == 0xFF {
                // Client asks us to flush partially read input.
                clear_line_buf(&mut buffer);
                too_long = false;
                continue;
            }
            if byte == b'\n' {
                if too_long {
                    too_long = false;
                    clear_line_buf(&mut buffer);
                    if !send(
                        port,
                        &mut out,
                        false,
                        &reply_err("InvalidParameter", "line too long"),
                    )? {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    continue;
                }
                let line = String::from_utf8_lossy(&buffer).trim().to_string();
                clear_line_buf(&mut buffer);
                if line.is_empty() {
                    continue;
                }
                let response = handle(&line);
                if response.shutdown {
                    if dry_run_shutdown {
                        eprintln!("recguest: dry run, not powering off");
                    } else if let Err(e) = poweroff() {
                        eprintln!("recguest: {e}");
                        let _ = send(port, &mut out, false, &reply_err("GenericError", &e))?;
                    }
                    continue;
                }
                if !send(port, &mut out, response.delimited, &response.body)? {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            } else if too_long {
                continue;
            } else if buffer.len() >= MAX_LINE_BYTES {
                too_long = true;
                clear_line_buf(&mut buffer);
            } else {
                buffer.push(byte);
            }
        }
    }
}

struct Options {
    port: String,
    explicit_port: bool,
    dry_run_shutdown: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        port: DEFAULT_PORT.to_string(),
        explicit_port: false,
        dry_run_shutdown: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => {
                opts.port = args.next().ok_or("--port needs a path")?;
                opts.explicit_port = true;
            }
            s if s.starts_with("--port=") => {
                let val = &s["--port=".len()..];
                if val.is_empty() {
                    return Err("--port needs a path".to_string());
                }
                opts.port = val.to_string();
                opts.explicit_port = true;
            }
            "--dry-run-shutdown" => opts.dry_run_shutdown = true,
            "--version" | "-V" => {
                println!("recguest {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("recguest — QEMU guest agent\nusage: recguest [--port <path>] [--dry-run-shutdown] [--version]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument {other:?} (try --help)")),
        }
    }
    Ok(opts)
}

fn main() {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("recguest: {e}");
            std::process::exit(2);
        }
    };
    let mut port = match open_port(&opts.port) {
        Ok(p) => p,
        Err(e) => {
            if opts.explicit_port {
                eprintln!("recguest: cannot open {}: {e}", opts.port);
                std::process::exit(1);
            }
            // No virtio port: not a VM (or no agent channel). Clean exit.
            eprintln!("recguest: no guest agent port ({}): not a VM, exiting", opts.port);
            return;
        }
    };
    if opts.dry_run_shutdown {
        eprintln!("recguest: dry-run shutdown enabled (test only)");
    }
    if let Err(e) = serve(&mut port, opts.dry_run_shutdown) {
        eprintln!("recguest: port loop ended: {e}");
        std::process::exit(1);
    }
}
