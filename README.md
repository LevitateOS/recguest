# recguest

A QEMU guest agent in Rust for LevitateOS and AcornOS, in place of the upstream
`qemu-guest-agent`.

## What it does

It speaks the guest-agent JSON protocol over the virtio-serial port
`/dev/virtio-ports/org.qemu.guest_agent.0`, with an allowlist of five commands:
`guest-ping`, `guest-sync`, `guest-sync-delimited`, `guest-info` and
`guest-shutdown`. Anything else, and malformed JSON, is refused without ending
the loop. There is no `guest-exec` and no filesystem freeze; those would be
separate decisions. Outside a VM (no virtio port) it exits cleanly. While no
host program is connected to the port, it waits for one.

`guest-shutdown` runs the system's `poweroff` command. As the protocol has it,
there is no answer on success; if `poweroff` fails, the answer is an error.

## Where it runs

The builder puts `recguest` in the system image (`distro/builder`,
`LIVE_TOOLS`), and the desktop system starts it only when the machine has the
virtio port: a systemd unit with that condition, or the `vm-guest-agents`
OpenRC service. A base system carries the binary and starts nothing
(`distro/builder/os-recipes/installed-system.rhai`, `desktop_services`).

## Check

Host-side protocol check (no VM needed; drives the binary over a PTY):

```sh
cargo build -p recguest
cargo run -p recguest --example protocol_check -- ./target/debug/recguest
```

It asserts the ping, sync, sync-delimited (raw `0xFF` sentinel) and info
replies, that unknown commands and malformed JSON are refused, that reads of 0
bytes neither end the agent nor keep a half-read request, and that a dry-run
shutdown sends no answer.

Not yet checked: booting LevitateOS and AcornOS under recqemu and driving
`guest-ping`, `guest-info` and `guest-shutdown` from the host. The design notes
are in `docs/rec-runtime-ports.md` in the LevitateOS repository.
