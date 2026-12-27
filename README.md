# coakka-http-runtime-rust

![CoAkka](https://raw.githubusercontent.com/phuong-tran/coakka-samples/a539dfcd7dc8d93c5b1c61b1324899af13d47ca6/docs/common/assets/brand/coakka-logo.png)

**Your work. Your language. Connected.**

CoAkka HTTP Runtime for Rust 2.5.2 lets you serve HTTP APIs, stream data
and call upstream services. Write handlers in Rust and drive them on
your own thread. The native Core handles connections, routing and limits.

[CoAkka Portal](https://coakka.io) · [Source code](https://github.com/phuong-tran/coakka-http-runtime-rust) · [Benchmarks](https://github.com/phuong-tran/coakka-publish/blob/main/coakka-http-runtime/benchmark/README.md) · [Replay guide](https://github.com/phuong-tran/coakka-publish/blob/main/docs/pi5-benchmark-quickstart.md)

[CoAkka Runtime](https://github.com/phuong-tran/coakka-publish/tree/main/coakka-runtime) connects named handlers across languages and processes for requests, replies and events.
[CoAkka Logger](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-logger/README.md) provides bounded application logging with explicit delivery outcomes.

## Contents

- [Overview](#overview)
- [Install and quickstart](#install-and-quickstart)
- [Compatibility and versions](#compatibility-and-versions)
  - [Reading the version](#reading-the-version)
- [Upgrade or migrate](#upgrade-or-migrate)
- [Features and guides](#features-and-guides)
  - [Buffered routes](#buffered-routes)
  - [Protocols and TLS](#protocols-and-tls)
  - [Streaming and outbound calls](#streaming-and-outbound-calls)
  - [Monitoring and live changes](#monitoring-and-live-changes)
- [Deployment](#deployment)
- [Samples, benchmarks and support](#samples-benchmarks-and-support)
- [Sponsorship](#sponsorship)
- [License](#license)

## Overview

Use `Service` for buffered routes and `Runtime` to drive individual events.
For example, an HTTP handler can ask a named inventory handler for a stock
count and log the result. You can use each product independently.

- [Serve files and web frontends](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-http-runtime/guides/file-delivery.md).
- [Build HTTP APIs and send outbound requests](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-http-runtime/reference/FEATURES.md).
- [Choose HTTP/1.1, HTTP/2 or HTTP/3](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-http-runtime/guides/http-versions/README.md).
- [Stream uploads and responses, SSE and WebSocket messages](https://github.com/phuong-tran/coakka-publish/blob/main/docs/coakka-http-runtime/operations/operations.md).
- [Configure TLS and mutual TLS](https://github.com/phuong-tran/coakka-publish/blob/main/docs/coakka-http-runtime/operations/tls-and-mtls.md).
- [Monitor health and change live settings](https://github.com/phuong-tran/coakka-publish/blob/main/docs/coakka-http-runtime/operations/observability-and-monitoring.md).

## Install and quickstart

Use Rust 1.77.2 or newer and the standard linker for your target. On Windows
use the MSVC toolchain. Cargo selects the native package for your target
and verifies it against the connector's locked SDK during the build.
You can run the example without installing a separate SDK.

```sh
cargo new --bin hello
cd hello
cargo add coakka-http-runtime-rust@=2.5.2
```

Replace `src/main.rs` with the following program.

```rust
use coakka_http_runtime::{Event, Response, Service};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut service = Service::builder()
        .listen("127.0.0.1:8080")
        .get_without_request("/hello", || Response::text("hello\n"))
        .start()?;
    println!("GET http://127.0.0.1:{}/hello", service.port()?);
    loop {
        match service.serve_once(Duration::from_secs(10))? {
            Event::Responded => service.begin_drain()?,
            Event::Terminal | Event::Cancelled | Event::Idle => break,
        }
    }
    service.close()?;
    println!("closed");
    Ok(())
}
```

Run `cargo run`. Within ten seconds of startup, run
`curl http://127.0.0.1:8080/hello` in a second shell. Expect `hello` in
the client and `closed` on the server. This one-request example also
closes on idle timeout. For a long-running service keep reading during
drain and check `drain_state()` before shutdown. A response accepted by
Core can still be interrupted before the client receives it.

## Compatibility and versions

| Target suffix | Native requirement |
| --- | --- |
| `linux-aarch64`, `linux-x86_64` | glibc 2.28 or newer, including x86-64 WSL2 |
| `macos-aarch64` | macOS 11 or newer on Apple silicon |
| `windows-x86_64`, `windows-aarch64` | Windows with a matching MSVC target |

### Reading the version

In `2.5.2`, the first two numbers identify Core generation `2.5`. The final
`2` means this is the second Rust connector revision for that Core.
A connector revision can change packaging while keeping the same Core and ABI.

This Rust 2021 crate uses SDK `2.5.0` and ABI `10`. The build verifies the
headers, generated Rust declarations and native library against pinned hashes.
Startup checks the loaded ABI. Set `COAKKA_HTTP_SDK` to the absolute path of a
matching extracted SDK only when you need an explicit build input. An invalid
override stops the build.

## Upgrade or migrate

Change a previous exact pin or path dependency to
`coakka-http-runtime-rust = "=2.5.2"` under `[dependencies]` in `Cargo.toml`.
Keep `use coakka_http_runtime`. Remove any old SDK and loader environment
overrides to use the bundled library. Run `cargo check` and commit `Cargo.lock`.
The previous `2.5.1` release required a separate SDK, Python and bindgen.

## Features and guides

### Buffered routes

Use `get` if the handler needs request data, including credentials.
The handler receives owned bytes and can keep them after it returns.
Use `get_without_request` for a route that needs none. For a fixed
response header, `with_static_header` accepts static strings.
Use `with_header` for dynamic values. Core checks headers on submission.

Drive `Service::serve_once` and close the service on its starting thread.
Leave `Builder::cpu_policy` unset to inherit CPU placement. If you opt in,
Core applies the scope to the calling thread and new child threads can
inherit it. Check `Service::info()` for the effective settings.

### Protocols and TLS

| Listener | Rust configuration |
| --- | --- |
| Standalone | Call `Runtime::start` with the chosen `Configuration.protocol`. HTTP/2 and HTTP/3 require TLS. |
| MultiProtocol | Call `Runtime::start_multi` with `protocol: None` and TLS. One port serves HTTP/1.1 and HTTP/2 over TCP and HTTP/3 over UDP. |

For TLS, supply the certificate chain, private key, credential ID and
generation. For mutual TLS, also configure trust roots. MultiProtocol
accepts buffered routes. Core rejects streaming routes, file authorities,
WebSocket, outbound targets, monitoring and live TLS rotation in this profile.
Read `Runtime::runtime_info()` for capabilities and `info()` on a running
instance for effective settings.

### Streaming and outbound calls

On a standalone `Runtime`, choose the operation that matches the work.

| Task | Rust API |
| --- | --- |
| Receive a streaming upload | Register `RouteFlags::STREAMING_REQUEST` and read the head, data, optional trailers and end with `take`. |
| Serve a file | Pass the configured file authority ID and encoded path (for example, `b"/asset.txt"`) to `respond_file`. |
| Stream a response or SSE | Use `start_stream` or `start_sse`, wait for writable credit, write data with `write_stream` or `write_sse`, then call `finish_stream` once. |
| Exchange WebSocket messages | Use `accept_websocket`, `take_websocket`, `send_websocket` and `close_websocket`. |
| Call an upstream service | Keep the handle from `submit_outbound`, read results with `take_outbound` and use `cancel_outbound` to request cancellation. |

Keep consuming terminal events during drain. A cancellation indication
and a terminal event are separate observations.

### Monitoring and live changes

Monitoring starts off. On a standalone `Runtime`, check `monitor_enabled()`,
use `monitor_apply` to change collection and read bounded event pages with
`monitor_read`. Use `publish_routes`, `rebind` or `reload_tls` for supported
live changes. Check both the call result and Core's reported outcome.
Changing protocol profile or security mode requires a new runtime.

## Deployment

`cargo run` sets up the local library search path. To ship a standalone
application, build with `cargo build --release --message-format=json` and find
the connector's `build-script-executed` message. Copy the library from
`lib/` under its `out_dir` and retain its license and notices.

- On Windows, place `coakka_http_host.dll` beside the executable.
- On Linux, preserve the library symlinks and use an application-relative
  runpath such as `$ORIGIN/lib` for a sibling `lib/` directory.
- On macOS, preserve the dylib symlinks and link with a runpath such as
  `@executable_path/lib` before signing the app.

Use a trusted library directory on servers, edge devices and in containers.

For HTTP/3 expose UDP as well as TCP when serving all three protocols.
Allow time for drain before terminating a process or Kubernetes pod.

## Samples, benchmarks and support

- [CoAkka Samples](https://github.com/phuong-tran/coakka-samples) contains runnable examples and the [HTTP feature index](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-http-runtime/reference/FEATURES.md).
- [CoAkka Publish](https://github.com/phuong-tran/coakka-publish) contains SDK records, manifests and [benchmark results](https://github.com/phuong-tran/coakka-publish/blob/main/coakka-http-runtime/benchmark/README.md).

For technical help email [support@coakka.io](mailto:support@coakka.io).
For general inquiries email [contact@coakka.io](mailto:contact@coakka.io).
Report security concerns privately through the repository reporting
channel or mark your support email as a security report.
See [Contact and support](https://github.com/phuong-tran/coakka-samples/blob/main/docs/common/contact-and-support.md).

## Sponsorship

Support CoAkka through [GitHub Sponsors](https://github.com/sponsors/phuong-tran)
or [Ko-fi](https://ko-fi.com/phuongnamtran).

For sponsorship or licensing inquiries contact [contact@coakka.io](mailto:contact@coakka.io).

## License

The Rust connector is under the [Apache License 2.0](https://github.com/phuong-tran/coakka-samples/blob/main/LICENSE).
The bundled native library carries its own license and notices.
See [Package licensing](https://github.com/phuong-tran/coakka-samples/blob/main/docs/common/package-licensing.md).
