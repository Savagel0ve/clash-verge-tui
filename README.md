# clash-tui

A terminal UI for managing a running Clash/mihomo external controller on machines without a desktop environment.

## Features

- View proxy groups and nodes.
- Switch the selected node in a proxy group.
- Test latency for one node or all visible nodes.
- Filter nodes by name.
- View active connections and close one or all connections.
- View loaded rules.
- Download and switch subscription profiles.
- Switch Clash/mihomo mode: rule, global, direct.
- Show runtime version, active mode, current group, and current node in the header.

## Run

Make sure Clash/mihomo is running with an external controller, for example:

```yaml
external-controller: 127.0.0.1:9090
secret: your-secret
```

Then run:

```bash
MIHOMO_CONTROLLER=http://127.0.0.1:9090 MIHOMO_SECRET=your-secret cargo run
```

If there is no controller secret, omit `MIHOMO_SECRET`.

Optional environment variables:

```bash
MIHOMO_TEST_URL=https://www.gstatic.com/generate_204
MIHOMO_TIMEOUT_MS=5000
```

## Subscriptions

Subscriptions are read from:

```text
~/.config/clash-tui/subscriptions.txt
```

Use one subscription per line:

```text
My subscription|https://example.com/api/v1/client/subscribe?token=...
```

On the `Subscriptions` tab, press `Enter` to download the selected subscription, cache it under `~/.config/clash-tui/profiles/`, inject the current `external-controller` and `secret`, then ask mihomo to reload that profile.

## Keys

- `Tab` / `Shift-Tab`: switch tabs
- `h` / `l` or left / right: switch proxy groups
- `j` / `k` or up / down: move selection
- `Enter`: switch to selected node
- `t`: test all visible nodes
- `T`: test selected node
- `f`: filter nodes
- `i`: toggle subscription info nodes
- `r`: refresh
- `Enter` on Subscriptions tab: download and switch subscription
- `d`: close selected connection
- `D`: close all connections
- `1`: rule mode
- `2`: global mode
- `3`: direct mode
- `?`: help
- `q` or `Ctrl-C`: quit
