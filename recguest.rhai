const RECIPE_API = 1;
// recguest, the agent for a virtual machine. It starts only when the machine has the
// virtio port.
//
// PACKAGE.version and the url and sha256 of SOURCES are filled in by whoever makes a
// system or publishes an update. Recipe starts nothing to install this.
const NEEDS = #{
    outputs: #{ system: "directory" },
    network: ["github.com:443", "release-assets.githubusercontent.com:443", "objects.githubusercontent.com:443"],
    network_max_bytes: 33554432,
};

const ABOUT = #{
    kind: "system",
    part_of_system: true,
    category: "utilities",
    libc: ["glibc", "musl"],
    details: "recguest lets the host of a virtual machine shut it down, see it and work with it. On a real computer it does not run.",
    homepage: "https://github.com/LevitateOS/recguest",
    license: "MIT OR Apache-2.0",
};

const PACKAGE = #{ name: "recguest", version: "0.0.0", description: "The guest agent for virtual machines" };

const SOURCES = #{
    glibc: #{
        url: "https://github.com/LevitateOS/prebuilt/releases/download/unfilled/recguest-systemd.tar.gz",
        sha256: "0000000000000000000000000000000000000000000000000000000000000000",
        strip: false,
        libc: "glibc",
    },
    musl: #{
        url: "https://github.com/LevitateOS/prebuilt/releases/download/unfilled/recguest-openrc.tar.gz",
        sha256: "0000000000000000000000000000000000000000000000000000000000000000",
        strip: false,
        libc: "musl",
    },
};

const FILES = [
    ["glibc/usr/bin/recguest", "usr/bin/recguest", 0o755],
    ["glibc/usr/lib/systemd/system/recguest.service", "usr/lib/systemd/system/recguest.service", 0o644],
    ["glibc/usr/lib/udev/rules.d/60-recguest.rules", "usr/lib/udev/rules.d/60-recguest.rules", 0o644],
    ["glibc/usr/share/licenses/recguest/LICENSE-MIT", "usr/share/licenses/recguest/LICENSE-MIT", 0o644],
    ["glibc/usr/share/licenses/recguest/LICENSE-APACHE", "usr/share/licenses/recguest/LICENSE-APACHE", 0o644],
    ["glibc/usr/share/licenses/recguest/THIRD-PARTY-LICENSES.txt", "usr/share/licenses/recguest/THIRD-PARTY-LICENSES.txt", 0o644],
    ["musl/usr/bin/recguest", "usr/bin/recguest", 0o755],
    ["musl/etc/init.d/vm-guest-agents", "etc/init.d/vm-guest-agents", 0o755],
    ["musl/etc/runlevels/default/", "etc/runlevels/default/"],
    ["musl/usr/share/licenses/recguest/LICENSE-MIT", "usr/share/licenses/recguest/LICENSE-MIT", 0o644],
    ["musl/usr/share/licenses/recguest/LICENSE-APACHE", "usr/share/licenses/recguest/LICENSE-APACHE", 0o644],
    ["musl/usr/share/licenses/recguest/THIRD-PARTY-LICENSES.txt", "usr/share/licenses/recguest/THIRD-PARTY-LICENSES.txt", 0o644],
];
