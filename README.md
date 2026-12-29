# recguest

A small QEMU guest agent in Rust. It lets the host of a virtual machine ask whether the system inside is alive, and shut it down cleanly.

LevitateOS, EmberOS and AcornOS carry it in place of `qemu-guest-agent`. It does much less on purpose: the host cannot run commands in the guest, read or write its files, or freeze its filesystems through it.

## What it answers

recguest speaks the [QEMU guest agent protocol](https://www.qemu.org/docs/master/interop/qemu-ga-ref.html) on `/dev/virtio-ports/org.qemu.guest_agent.0`, and knows five commands:

| Command | Answer |
| --- | --- |
| `guest-ping` | an empty answer: the system is alive |
| `guest-sync`, `guest-sync-delimited` | the number the host sent, so both sides are in step |
| `guest-info` | the version and these five commands |
| `guest-shutdown` | runs the system's `poweroff`; no answer when it works, an error when it does not |

Everything else, and input that is not valid JSON, gets an error, and recguest goes on. It cannot restart the guest: `guest-shutdown` with the mode `reboot` is refused.

## Use

On LevitateOS, EmberOS and AcornOS there is nothing to do: the service starts by itself when the machine has the guest agent port, and never on a real computer. Give the virtual machine that port in libvirt with:

```xml
<channel type='unix'>
  <target type='virtio' name='org.qemu.guest_agent.0'/>
</channel>
```

Then, on the host:

```sh
virsh qemu-agent-command <machine> '{"execute":"guest-ping"}'
virsh shutdown <machine> --mode agent
```

By hand: `recguest [--port <path>] [--dry-run-shutdown] [--version]`. Without a port it says so and exits.

## Building

recguest is built inside the LevitateOS repository, with the crates it shares (Linux x86_64, Rust 1.93 or newer):

```sh
git clone --recurse-submodules https://github.com/LevitateOS/LevitateOS.git
cd LevitateOS
cargo build --release -p recguest
```

The program is `target/release/recguest`. To try the protocol without a virtual machine:

```sh
cargo run -p recguest --example protocol_check -- ./target/release/recguest
```

## Package

[recguest.rhai](recguest.rhai) is its Recipe package. There is one archive for systemd and one for OpenRC, each the installed tree. It holds `usr/share/licenses/recguest/` with `LICENSE-MIT`, `LICENSE-APACHE` and the build's `THIRD-PARTY-LICENSES.txt`, and:

| In the archive | From |
| --- | --- |
| `usr/bin/recguest` | the program |
| `usr/lib/systemd/system/recguest.service` (systemd) | [dist/recguest.service](dist/recguest.service) |
| `usr/lib/udev/rules.d/60-recguest.rules` (systemd) | [dist/60-recguest.rules](dist/60-recguest.rules) |
| `etc/init.d/vm-guest-agents`, 0755 (OpenRC) | [dist/recguest.openrc](dist/recguest.openrc) |
| `etc/runlevels/default/vm-guest-agents` (OpenRC) | a relative link, `../../init.d/vm-guest-agents` (Recipe refuses an absolute one in an archive) |

## License

MIT OR Apache-2.0, at your choice: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
