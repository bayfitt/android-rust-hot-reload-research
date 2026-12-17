# Rust peer-to-peer networking for Android recording rooms

Reviewed 17 December 2026. The target is a recording room where one phone
admits peers and receives completed tracks. Each pair exchanges live media on
a direct link. Rooms can run on a local network and use an Internet
rendezvous service across networks. This review draws on upstream source,
release artifacts, and published CI results.

**Decision.** Use the room’s invitation protocol, STUN on the underlying
UDP socket, and a user-space WireGuard library. A local room can use LAN
discovery. Across networks, a compatible DERP service can pass encrypted
introductions. Require direct UDP for live media.
A full Tailscale client and control server become relevant when stock tailnet
devices or tailnet policy are product requirements.
[RFC 8489](https://www.rfc-editor.org/rfc/rfc8489) ·
[Tailscale DERP protocol](https://github.com/tailscale/tailscale/blob/main/derp/README.md)

## Control and clients

| Candidate | What the reviewed revision provides | Fit |
| --- | --- | --- |
| Railscale v0.3.3 | Rust TS2021 control server with SQLite or PostgreSQL and embedded DERP/STUN. Its manual VM fixture uses official Tailscale clients. PolyForm Noncommercial terms apply. | Its SQLite configuration fits a single-host lab. The published evidence here establishes the manual test definition. [Release](https://github.com/mushrowan/railscale/releases/tag/v0.3.3) · [Manual test](https://github.com/mushrowan/railscale/blob/main/nix/tests/cli-integration-attest.exs) · [License](https://github.com/mushrowan/railscale/blob/main/LICENSE) |
| rscale 0.1.7 | Apache-2.0 Rust TS2021 server with PostgreSQL, an admin API and console, DERP, WebSocket DERP, and STUN. June CI passed two-client visibility and ping checks against official stable and unstable Linux Tailscale images. | Stronger published stock-client evidence among these two servers. The run establishes the official Linux combinations it exercised. [Release](https://github.com/oksyd/rscale/releases/tag/0.1.7) · [CI run](https://github.com/oksyd/rscale/actions/runs/27925914426) |
| Tailscale `tailscale-rs` v0.7.1 | Official preview with Rust, C, Elixir, and Python APIs. Its full client lists Linux, macOS, and Windows as supported. Android and private DERP are on its unsupported list. | The standalone `ts_derp` crate supplies a narrower client API for introductions. Verify the chosen relay against that API independently. [Full client](https://github.com/tailscale/tailscale-rs/blob/v0.7.1/README.md) · [`ts_derp` API](https://github.com/tailscale/tailscale-rs/blob/v0.7.1/crates/net/underlay/ts_derp/src/lib.rs) |
| GeiserX `tailscale-rs` v0.68.0 | The broadest application-embedding fork reviewed. It documents STUN/Disco direct paths with DERP fallback, MagicDNS, and route/exit-node support. Its experimental runtime opt-in remains in place, and the supported-platform list omits Android. | Useful for studying full tailnet embedding and endpoint changes. Privacy-sensitive Android use requires separate target and security evidence. [Release](https://github.com/GeiserX/tailscale-rs/releases/tag/v0.68.0) · [Platform and security caveats](https://github.com/GeiserX/tailscale-rs/blob/v0.68.0/docs/caveats.md) |
| GeiserX `tailscaled-rs` v0.71.0 | `tailnetd` and `tnet` wrap the same GeiserX engine. The daemon defaults to a user-space smoltcp stack and offers system TUN separately. December CI passed the Headscale join and map test. | A candidate for a system daemon on supported hosts. A Railscale or rscale pairing with this client remains a separate end-to-end test. [Engine pin and TUN feature](https://github.com/GeiserX/tailscaled-rs/blob/v0.71.0/Cargo.toml) · [Headscale CI job](https://github.com/GeiserX/tailscaled-rs/actions/runs/49836997943/job/153559996536) |
| `signal-slot/tailnet-rs` | `tailnet` uses `alloc` for its I/O-free protocol state machines and smoltcp for TCP termination. Standard-library drivers and an ESP-IDF adapter provide host I/O. | A candidate for constrained devices. Android I/O and lifecycle integration would be separate work. [Crate layout](https://github.com/signal-slot/tailnet-rs/blob/e4d16017990f56705e6ff2d4baddac95cd9c460e/README.md) |
| `agentsea/tailscale.rs` | Rust wrapper around the hosted Tailscale v2 management API. | Useful for administration such as issuing auth keys. Room peers need a transport. [Client source](https://github.com/agentsea/tailscale.rs/blob/baa1bd8a77207509f746e823a6e999976538f96f/src/lib.rs) |

The recent `brianmacy/tailscale-rs` work includes transport recovery and
keepalive changes. The `juancgomezm-s` fork’s Opal work targeted a MIPS pilot.
Both are relevant when those specific problems are on the critical path.
[Brian Macy fork](https://github.com/brianmacy/tailscale-rs) ·
[Opal pilot fork](https://github.com/juancgomezm-s/tailscale-rs)

## Rendezvous and tunnel

- **Self-hosted DERP.** Rust Tailcat includes a small DERP server. Keelscale
  v0.8.9 documents a `/derp` server with STUN and client admission for Linux
  and FreeBSD. Verify the app’s exact DERP client and server for introductions,
  then observe media using direct UDP.
  [Rust Tailcat](https://github.com/tailscale-insiders/tailcat.rs) ·
  [Keelscale v0.8.9](https://github.com/viogus/keelscale/blob/v0.8.9/README.md)
- **Other protocols.** Iroh’s DERP-derived relay uses its own `/relay`
  WebSocket protocol and endpoint identities. `spry-turn` offers STUN/TURN
  and optional public advertisements for TURN relays over Nostr. `rustun`
  provides asynchronous STUN clients and servers. TURN becomes relevant if
  the product permits a media relay. A room that only needs STUN Binding
  can keep an existing working STUN implementation.
  [Iroh wire protocol](https://github.com/n0-computer/iroh/blob/v1.7.0/iroh-relay/src/http.rs) ·
  [spry-turn](https://github.com/forgesworn/spry-turn) ·
  [rustun](https://github.com/sile/rustun)
- **WireGuard.** BoringTun supplies the portable packet engine. GotaTun is
  an actively released Mullvad fork with Android targets. Its v0.11.0
  `gotatun-noise` API differs from BoringTun’s `Tunn` interface. Assured’s
  audit covered GotaTun v0.2.0 and excluded DAITA, the CLI, and dependencies.
  The GeiserX engine already uses its own `ts_tunnel`. Swapping a tunnel
  engine is an independent integration from changing TS2021 servers.
  [BoringTun](https://github.com/cloudflare/boringtun) ·
  [GotaTun v0.11.0](https://github.com/mullvad/gotatun/releases/tag/v0.11.0) ·
  [Public audit](https://mullvad.net/en/blog/2026/3/6/a-security-audit-of-gotatun-is-now-available) ·
  [GeiserX tunnel manifest](https://github.com/GeiserX/tailscale-rs/blob/v0.68.0/ts_tunnel/Cargo.toml)

## What to verify on devices

1. Check room enrollment and endpoint exchange. Prove the exact DERP
   client/server pair separately from peer traffic. For stock tailnet
   support, pin client and server revisions and check TS2021 registration,
   map updates, peer discovery, and direct connectivity as distinct steps.
2. Require an authenticated direct UDP path and bidirectional media between
   two guests. Terminate the coordinator and wait past any previous presence
   timeout. Exercise an already-open connection and a network change as
   distinct cases. Inspect the selected path and packet counters.
3. Transfer a recorded file after the host is reachable. Compare its digest
   and decode it on the receiving phone. Exercise a blocked-UDP network
   and check that the app reports unavailable live connectivity and preserves
   the local recording.

Hard NAT and blocked UDP can make direct-only connections unavailable. The
ACM IMC 2026 study of IPFS hole punching reports about 70% success once its
prerequisites succeeded. That measurement applies to the study’s libp2p
connections. Test the room’s own network matrix.
[Tailscale connection types](https://tailscale.com/docs/reference/connection-types) ·
[IMC paper, authors’ copy](https://arxiv.org/abs/2604.12484)
