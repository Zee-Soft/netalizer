# netalizer-device-agent

Agent that runs on a **Netalizer Device** — the multi-network hardware unit
that taps every network it is wired to and re-publishes everything it sees
onto NATS, where the rest of the Netalizer stack consumes it.

The first generation Device is a **Raspberry Pi 4** with a
[Waveshare 2-CH CAN FD HAT](https://www.waveshare.com/wiki/2-CH_CAN_FD_HAT)
giving 2× CAN-FD channels (`can0`, `can1`) plus the Pi's built-in Gigabit
Ethernet (`eth0`). The agent is hardware-agnostic; future Devices (more CAN
channels, LIN, FlexRay, automotive Ethernet, …) just add new tap modules.

```mermaid
flowchart LR
    canbus0([CAN bus 0]) --> can0[can0]
    canbus1([CAN bus 1]) --> can1[can1]
    ethnet([Ethernet network]) --> eth0[eth0]

    subgraph device["Netalizer Device (Pi 4 + 2-CH CAN FD HAT)"]
        can0 --> tap_can["tap::can<br/>(socketcan)"]
        can1 --> tap_can
        eth0 --> tap_eth["tap::eth<br/>(libpcap)"]
        tap_can --> agent["netalizer-device-agent<br/>(Rust, async)"]
        tap_eth --> agent
        agent --> local_nats[(local nats-server<br/>JetStream, leaf node)]
    end

    local_nats <-->|leaf link| central_nats[(central NATS cluster<br/>JetStream)]
    central_nats --> server["netalizer-server"]
    central_nats --> ui["netalizer-web UI"]
```

The agent always speaks to the *local* NATS server on the device
(`nats://127.0.0.1:4222`). In production that local server is a
**leaf node** of the central cluster, so subjects published by the agent
are transparently fanned out to the central server and to other devices.
This keeps the agent decoupled from network connectivity to the central
site — frames buffer in the local JetStream while the leaf link is down.

## NATS subjects

For every configured interface, the agent uses three subjects derived from a
stable **device id** (defaults to the host's `/etc/hostname`):

| Direction | Subject                                                            |
| --------- | ------------------------------------------------------------------ |
| RX        | `netalizer.device.<device_id>.bus.<kind>.<iface>.rx`               |
| TX        | `netalizer.device.<device_id>.bus.<kind>.<iface>.tx`               |
| Heartbeat | `netalizer.device.<device_id>.heartbeat`                           |

`<kind>` is `can` for SocketCAN interfaces and `eth` for libpcap Ethernet
interfaces. Useful wildcards:

- `netalizer.device.>` — every frame and heartbeat from every Device.
- `netalizer.device.*.bus.can.>.rx` — all CAN traffic, every Device.
- `netalizer.device.lab-pi-1.bus.>.rx` — everything captured by one Device.
- `netalizer.device.*.heartbeat` — fleet inventory pings (used by the
  central server's device registry).

### Frame envelope (RX/TX)

Every published bus frame is the **ANDF binary `Frame`** (see
[`data/andf-files/frame.yml`](../../../data/andf-files/frame.yml)). All
multi-byte integers are big-endian, all bit fields are MSB-first.

```text
 offset  size  field
 ------  ----  -----
   0      1   version            (currently 1)
   1      8   timestamp.seconds  (u64, Unix epoch)
   9      8   timestamp.nanos    (u64)
  17      1   type               1=CAN, 2=LIN, 3=Ethernet
  18      1   network            device-local interface index (0,1,…)
  19    ...   payload            kind-specific (see below)
```

CAN payload — [`data/andf-files/can/can.yml`](../../../data/andf-files/can/can.yml):

```text
 0..4   arb_id (u32, 29-bit IDs use the low bits)
 4      flags (MSB-first):
          7 extended  6 error  5 remote  4 fd
          3 received  2 brs    1 esi     0 reserved
 5      data_length (bytes)
 6..    data
```

Ethernet payload — [`data/andf-files/ethernet/ethernet.yml`](../../../data/andf-files/ethernet/ethernet.yml)
defines an outer `ETH_Frame` group:

```text
 0      EthernetMeta (1 byte today)
          7 fcs_present   6..0 reserved (must be 0)
 1..    L2 Ethernet frame: dst_mac | src_mac | ethertype | l2_payload
        [ | fcs (4 bytes) iff meta.fcs_present ]
```

Capture-time facts that aren't part of Ethernet itself live in
`EthernetMeta`, so the inner `Ethernet` decoding stays a pure mirror of
IEEE 802.3 and can grow with new metadata (link speed, capture direction,
VLAN-stripped flag, …) without changing the L2 layout. The `fcs_present`
flag exists because pcap (`DLT_EN10MB`) does not specify whether the
trailing 32-bit FCS is included — it depends on the capture source.
libpcap on Linux (and the agent on the Pi) strips it and emits
`meta = 0x00`; hardware taps and many MF4 ETH_Frame producers keep it and
would emit `meta = 0x80`.

To inject a frame, publish the same binary `Frame` to the matching
`bus.<kind>.<iface>.tx` subject. The agent will validate the `type` byte
against the tap kind (CAN / Ethernet) and then forward the inner payload
bytes to the hardware. Subscribers can decode the envelope using the
workspace's
[`binary_parser`](../../../crates/binary_parser/) +
[`protocol_to_hook`](../../../crates/protocol_to_hook/) crates against the
same ANDF YAML files.

The `network` byte distinguishes physical channels behind the same kind on
one Device (e.g. `can0`→0, `can1`→1). Use `--can can0:N` to override the
auto-assigned index; otherwise interfaces get `0..n` in the order they
appear on the command line.

### Heartbeat payload

Heartbeats are JSON (not ANDF) because they are *fleet metadata* rather
than bus data. The central server uses them to populate the `/devices`
registry even before the device sees any traffic.

```json
{
  "device_id": "lab-pi-1",
  "agent_version": "0.1.0",
  "uptime_secs": 312,
  "interval_secs": 5,
  "interfaces": [
    {"kind": "can", "iface": "can0", "network": 0},
    {"kind": "can", "iface": "can1", "network": 1},
    {"kind": "eth", "iface": "eth0", "network": 0}
  ]
}
```

## Run

```bash
cargo run -p netalizer_device_agent -- \
    --device-id lab-pi-1 \
    --can can0 --can can1 \
    --eth eth0 \
    --nats-url nats://127.0.0.1:4222
```

Flags:

| Flag                          | Env var                    | Default                  |
| ----------------------------- | -------------------------- | ------------------------ |
| `--device-id`                 | `DEVICE_ID`                | hostname                 |
| `--can <iface>`               |                            | none (repeatable)        |
| `--eth <iface>`               |                            | none (repeatable)        |
| `--nats-url`                  | `NATS_URL`                 | `nats://127.0.0.1:4222`  |
| `--subject-prefix`            | `NATS_SUBJECT_PREFIX`      | `netalizer.device`       |
| `--heartbeat-interval-secs`   | `HEARTBEAT_INTERVAL_SECS`  | `5`                      |
| `--read-only`                 | `DEVICE_READ_ONLY`         | `false`                  |

`--read-only` disables the TX subscriptions (pure capture).
`--heartbeat-interval-secs 0` disables heartbeats.

## Run the whole stack locally (see live messages end-to-end)

Four processes need to be alive: **NATS**, **netalizer-server**, the
**web UI**, and **one device** (real Pi, a Linux box, or any host that
can run `socketcan` / `libpcap`).

1. **Bring up Postgres + MinIO + NATS + the server** (one command):

   ```bash
   cd /path/to/netalizer
   make service-up s=netalizer-server e=local
   ```

   This starts the dependencies the server declares in
   `services/rust/netalizer-server/service.yml` and runs the server
   itself on `http://127.0.0.1:9002` with `cargo watch` hot-reload. The
   NATS server inside that compose is exposed on `127.0.0.1:4222`.

2. **Start the web UI**:

   ```bash
   cd apps/web/netalizer
   npm install     # first time only
   npm run dev     # http://localhost:5173
   ```

3. **Run a device agent.** On a real Pi it runs as the systemd unit
   described below — but for development on a Linux laptop you can run
   it directly:

   ```bash
   # virtual CAN for testing without hardware:
   sudo modprobe vcan
   sudo ip link add dev vcan0 type vcan && sudo ip link set up vcan0

   DEVICE_ID=dev-laptop-1 \
   NATS_URL=nats://127.0.0.1:4222 \
   cargo run -p netalizer_device_agent -- --can vcan0
   ```

   On macOS `socketcan` / `libpcap` aren't available; run the agent on a
   Pi or any Linux box and point `NATS_URL` at your Mac's IP (the server's
   compose binds NATS on `0.0.0.0:4222`).

4. **Register the device once in the UI.** Open
   <http://localhost:5173/devices> → **Register**. Paste the same
   string you used for `--device-id` / `DEVICE_ID` into the `agentId`
   field, give it a display name, optionally pick a vehicle. The row
   lights up green as soon as the next heartbeat hits NATS.

5. **Inject test traffic** and watch it stream into the UI:

   ```bash
   # in another shell on the same Linux box
   cansend vcan0 123#DEADBEEF
   ```

   The frame should appear immediately in the live view for that device
   (Devices → row → **Live**, or the vehicle detail panel if you
   assigned the device).

## Raspberry Pi setup (Waveshare 2-CH CAN FD HAT)

> Tested on **Raspberry Pi OS Bookworm (64-bit)** on Pi 4 / Pi 5. The
> on-Pi script targets the in-tree `mcp251xfd` driver (kernel ≥ 5.12) and
> works for both Waveshare 2-CH CAN FD HAT revisions (MCP2517FD and
> MCP2518FD, 40 MHz crystal).

All provisioning is automated by the scripts under
[`scripts/`](./scripts):

| Script                            | Runs on | What it does                                                  |
| --------------------------------- | ------- | ------------------------------------------------------------- |
| `flash-pi-headless.sh`            | host    | One-shot prep of a freshly flashed SD card (assigns serial)   |
| `device-ledger.sh`                | host    | Query the local ledger of every device this host has flashed  |
| `setup-waveshare-2ch-canfd.sh`    | Pi      | SPI overlays for CAN-FD, `can0`/`can1` brought up via systemd |
| `setup-pi-ap.sh`                  | Pi      | Wi-Fi access point on a virtual `uap0` (STA + AP concurrent)  |

The headless flash script copies the other two onto the SD card and
schedules them to run unattended on first boot, so you never need a
keyboard, monitor, or even a network the Pi already knows about.

### One-shot headless provisioning

> **Prerequisite:** install Raspberry Pi Imager — the script uses its
> CLI to download and write the OS image:
>
> ```bash
> brew install --cask raspberry-pi-imager   # macOS
> sudo apt install rpi-imager               # Debian / Ubuntu / Pi OS
> ```

1. Plug a blank SD card into your host. Find its raw device:

   ```bash
   diskutil list                   # macOS  -> e.g. /dev/disk4
   lsblk                           # Linux  -> e.g. /dev/sdb
   ```

   **Triple-check** this is the SD card, not an internal disk — the
   script will erase it.

2. Run the one-shot provisioner. Pass `BURN_DEVICE` and it will
   download Raspberry Pi OS Lite (64-bit) Bookworm with `rpi-imager
   --cli`, write+verify it, then immediately apply the headless
   customisation:

   ```bash
   cd services/rust/netalizer-device-agent/scripts

   # The serial becomes the device's hostname, AP SSID, and agent
   # --device-id all at once. Omit NETALIZER_SERIAL to auto-generate one
   # (nz-YYYYMMDD-HHMMSS-XXXX).
   BURN_DEVICE=/dev/disk4 \
   NETALIZER_SERIAL=nz-pilot-001 \
   PI_USERNAME=netalizer \
   PI_WIFI_SSID="HomeNetwork"   PI_WIFI_PASSWORD="hunter2" \
   AP_PASSWORD="netalizer-rocks" \
   AP_COUNTRY=US PI_TIMEZONE=America/Chicago \
   ./flash-pi-headless.sh
   ```

   The script will:

   - prompt for `yes` before erasing `BURN_DEVICE`,
   - run `rpi-imager --cli https://downloads.raspberrypi.com/raspios_lite_arm64_latest <device>`,
   - wait for the `bootfs` partition to re-mount,
   - enable SSH, create the user with a SHA-512 hashed password,
     authorize `~/.ssh/id_ed25519.pub`, configure hostname / locale /
     timezone, optionally provision Wi-Fi client credentials,
   - write `/etc/netalizer/device.conf` (sourced by the agent's systemd
     unit) so the device always announces itself with the assigned
     serial,
   - copy the on-Pi scripts to `/boot/firmware/`,
   - patch `cmdline.txt` to run a self-deleting `firstrun.sh` on first
     boot,
   - append a row to `scripts/flashed-devices.jsonl` recording the
     serial, hostname, operator and timestamp.

   You can also skip `BURN_DEVICE` and use the GUI Imager (or any other
   tool) to write the OS yourself — re-insert the card so `bootfs`
   re-mounts, then run the script with no `BURN_DEVICE` and it will
   only do the customisation step.

3. Eject the card, power up the Pi. ~3-5 minutes later (the Pi reboots
   itself once after installing the overlays):

   ```bash
   # via your existing network (mDNS hostname = serial)
   ssh netalizer@nz-pilot-001.local

   # or by joining the Pi's own access point
   #   SSID: nz-pilot-001    password: netalizer-rocks
   #   Pi IP: 192.168.50.1
   ssh netalizer@192.168.50.1
   ```

   First-boot log: `/boot/firmware/firstrun.log` on the Pi.

### Serial numbers and the device ledger

Every Netalizer Device has a single permanent **serial number** that is
used as:

- the agent's `--device-id` (and therefore the NATS subject segment),
- the Pi's hostname (mDNS name → `<serial>.local`),
- the Wi-Fi AP SSID,
- the `agentId` you paste into the **Register Device** form in the web
  UI.

The serial is assigned by `flash-pi-headless.sh`. Either pass it
explicitly:

```bash
NETALIZER_SERIAL=nz-pilot-001 ./flash-pi-headless.sh
```

or let the script generate one (`nz-YYYYMMDD-HHMMSS-XXXX`). The serial
is written into `/etc/netalizer/device.conf` on the Pi as `DEVICE_ID=…`,
and the agent's systemd unit picks it up via `EnvironmentFile=` — so
the agent always announces itself under the same identity, even if the
hostname is later changed.

Each successful flash also appends one JSON Lines row to a host-local
ledger at `services/rust/netalizer-device-agent/scripts/flashed-devices.jsonl`
(override with `NETALIZER_LEDGER=…`). Inspect it with the companion
script:

```bash
./scripts/device-ledger.sh ls               # tabular listing
./scripts/device-ledger.sh get nz-pilot-001 # one device, JSON
./scripts/device-ledger.sh grep ap_ssid     # any field matches pattern
./scripts/device-ledger.sh json | jq .      # raw stream, pipe-friendly
```

Recommended workflow when imaging a new device:

1. Run `flash-pi-headless.sh` (capture the printed serial).
2. Stick a physical label on the Pi with that serial.
3. Eject + boot the Pi.
4. Open `/devices` in the web UI → **Register** → paste the serial into
   `agentId`, set a friendly name, optionally assign it to a vehicle.
5. Keep `flashed-devices.jsonl` in a shared location (e.g. a private
   Git repo or an internal share) if multiple operators flash devices.

### Concurrent station + access-point Wi-Fi

`setup-pi-ap.sh` puts the Pi into a dual-role Wi-Fi mode using a virtual
`uap0` interface created on top of the same physical radio that runs
`wlan0`. The result:

```mermaid
flowchart LR
    client["phone / laptop"] -->|Wi-Fi join 'netalizer-pi'| uap0["uap0 (AP)<br/>192.168.50.1/24<br/>DHCP .50–.150"]

    subgraph pi["Raspberry Pi"]
        uap0 -.same radio.- wlan0["wlan0 (STA)<br/>DHCP uplink"]
        eth0["eth0<br/>DHCP uplink"]
    end

    wlan0 --> uplink([Wi-Fi uplink / internet])
    eth0 --> uplink
    uap0 -- NAT MASQUERADE --> uplink
```

- `hostapd` runs WPA2-PSK on `uap0`.
- `dnsmasq` hands out leases on `uap0` only — your home DHCP server is
  not touched.
- IPv4 forwarding + a `MASQUERADE` rule give AP clients internet via
  whichever uplink has the default route. With no uplink, AP clients
  still reach the Pi at `192.168.50.1` (so a technician in the field
  can plug into the vehicle, join the Pi's SSID, and browse the agent
  / a co-located web UI without any external network).
- The script is idempotent. To change SSID/password later:

  ```bash
  sudo AP_SSID=… AP_PASSWORD=… /boot/firmware/ap-setup.sh
  ```

AP tunables (env vars, all optional) live at the top of `setup-pi-ap.sh`:
`AP_SSID`, `AP_PASSWORD` (8–63 chars), `AP_COUNTRY`, `AP_CHANNEL`,
`AP_GATEWAY`, `AP_CIDR`, `AP_DHCP_START`, `AP_DHCP_END`, `AP_UPLINK`
(`auto` / `wlan0` / `eth0` / empty for no NAT).

### CAN bitrates

`setup-waveshare-2ch-canfd.sh` writes per-interface systemd-networkd
units (`/etc/systemd/network/80-can0.network`, `/80-can1.network`) so
`can0` / `can1` come back after every reboot. Defaults: 500 kbit/s
arbitration, 2 Mbit/s data, FD on. Override at install time:

```bash
FD_MODE=no CAN0_BITRATE=250000 CAN1_BITRATE=250000 \
    sudo /boot/firmware/can-setup.sh
```

Termination jumpers on the HAT are physical — enable them only on devices
at the physical ends of the CAN bus.

### Quick sanity check

```bash
dmesg | grep -i mcp251xfd
ip -details link show can0
ip -details link show can1

sudo apt install -y can-utils
candump can0
```

## Local NATS leaf node

In production the device runs its own `nats-server` configured as a leaf
of the central cluster. The agent stays pointed at `127.0.0.1:4222` and
never needs to know the central topology. Wiring up the leaf link itself
(JetStream retention, leaf credentials, central stream sourcing) is out of
scope for the agent — it is provisioned alongside the agent in the device
image.

## Run the agent as a service

After cross-compiling (or building on the Pi) install the binary at
`/usr/local/bin/netalizer-device-agent` and create
`/etc/systemd/system/netalizer-device-agent.service`:

```ini
[Unit]
Description=Netalizer Device agent
After=network-online.target can-up.service nats-server.service
Wants=network-online.target can-up.service nats-server.service

[Service]
Type=simple
# DEVICE_ID is written by flash-pi-headless.sh on first boot. It must match
# the 'agentId' you used when registering this device in the web UI.
EnvironmentFile=-/etc/netalizer/device.conf
Environment=RUST_LOG=info
Environment=NATS_URL=nats://127.0.0.1:4222
ExecStart=/usr/local/bin/netalizer-device-agent --can can0 --can can1 --eth eth0
# Promiscuous capture + raw injection on eth0 needs network capabilities.
AmbientCapabilities=CAP_NET_RAW CAP_NET_ADMIN
CapabilityBoundingSet=CAP_NET_RAW CAP_NET_ADMIN
NoNewPrivileges=yes
Restart=on-failure
RestartSec=2

[Install]
WantedBy=multi-user.target
```

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now netalizer-device-agent
journalctl -u netalizer-device-agent -f
```

## Cross-compiling from macOS

`socketcan` and `pcap` are Linux-only, so the Cargo.toml gates them behind
`cfg(target_os = "linux")`. macOS builds compile against stub tap modules
(useful for `cargo check`/`cargo clippy` in CI on a Mac), but you must build
on Linux to get a working binary. With [`cross`](https://github.com/cross-rs/cross):

```bash
rustup target add aarch64-unknown-linux-gnu
cargo install cross --locked
cross build -p netalizer_device_agent --release --target aarch64-unknown-linux-gnu
scp target/aarch64-unknown-linux-gnu/release/netalizer-device-agent \
    pi@<host>:/usr/local/bin/netalizer-device-agent
```

## Adding a new tap (LIN, FlexRay, automotive Ethernet, …)

1. Add a module under `src/tap/` (e.g. `src/tap/lin.rs`).
2. Implement `Tap`, `TapRx`, `TapTx` from `src/tap/mod.rs`.
3. Add a CLI flag in `src/main.rs` (e.g. `--lin <iface>`) and spawn the tap
   like the existing CAN/Eth taps.
4. Pick a `kind()` string — that becomes the new NATS subject segment, e.g.
   `netalizer.device.<id>.bus.lin.<iface>.rx`.

That is the only contract a new hardware type has to satisfy. The agent's
core loop, NATS plumbing, framing envelope, heartbeat publisher and systemd
unit are unchanged.
