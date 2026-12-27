# coakka-http-runtime-rust

![CoAkka](https://raw.githubusercontent.com/phuong-tran/coakka-samples/a539dfcd7dc8d93c5b1c61b1324899af13d47ca6/docs/common/assets/brand/coakka-logo.png)

**Your work. Your language. Connected.**

CoAkka HTTP Runtime for Rust 2.5.1 lets you serve HTTP APIs, stream data
and call upstream services. Write handlers in Rust and drive them on
your own thread. The native Core handles connections, routing and limits.

[CoAkka Portal](https://coakka.io) · [Source code](https://github.com/phuong-tran/coakka-http-runtime-rust) · [Benchmarks](https://github.com/phuong-tran/coakka-publish/blob/main/coakka-http-runtime/benchmark/README.md) · [Replay guide](https://github.com/phuong-tran/coakka-publish/blob/main/docs/pi5-benchmark-quickstart.md)

[CoAkka Runtime](https://github.com/phuong-tran/coakka-publish/tree/main/coakka-runtime) connects named handlers across languages and processes for requests, replies and events.
[CoAkka Logger](https://github.com/phuong-tran/coakka-samples/blob/main/docs/coakka-logger/README.md) provides bounded application logging with explicit delivery outcomes.

## Contents

- [Overview](#overview)
- [Install and quickstart](#install-and-quickstart)
- [Compatibility and versions](#compatibility-and-versions)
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

Install Rust 1.77.2 or newer, Python 3.11 or newer available as `python3`,
a native linker, libclang and the `bindgen` command. The tested CLI is
`bindgen-cli` 0.71.1. The build uses
the public headers from your local SDK. It needs no running daemon.

Download the **native 2.5.0** archive for your OS and CPU from the
[2.5.1 release assets](https://github.com/phuong-tran/coakka-http-runtime-go/releases/tag/v2.5.1).
Use the archive named `coakka-http-runtime-native-2.5.0-<target>.tar.gz`.
Verify its SHA-256 against the release checksums before extracting.
The same SDK supports multiple languages. You do not need to install Go.

On Linux ARM64, in a new directory with the verified archive, run

```sh
mkdir sdk
tar -xzf coakka-http-runtime-native-2.5.0-linux-aarch64.tar.gz -C sdk
export COAKKA_HTTP_SDK="$PWD/sdk"
export LD_LIBRARY_PATH="$COAKKA_HTTP_SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cargo new --bin hello
cd hello
cargo add coakka-http-runtime-rust@=2.5.1
```

On macOS set `COAKKA_HTTP_SDK` to the extracted directory and add its
`lib` directory to `DYLD_LIBRARY_PATH` for local testing. On Windows use
a Visual Studio developer shell and set `$env:COAKKA_HTTP_SDK` to the
absolute SDK directory. Add its `bin` directory to the start of
`$env:Path`. Use an SDK and Rust target of the same architecture.

To build from the [source repository](https://github.com/phuong-tran/coakka-http-runtime-rust), clone it beside your
`hello` project. In place of the registry command, run
`cargo add --path ../coakka-http-runtime-rust` from `hello`.
The same native SDK is required for both installation methods.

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

The crate uses Rust 2021. Version 2.5.1 is connector revision 1 on
Core generation 2.5, SDK 2.5.0, ABI 10. The first two numbers name
the Core generation. The third identifies the connector revision.
The build checks the SDK metadata, headers and native image against
the packaged lock. Startup checks the loaded ABI. Keep the matching
library on the loader path when you run the application.

## Upgrade or migrate

Use `coakka-http-runtime-rust = "=2.5.1"` under `[dependencies]` in
`Cargo.toml`. Replace any local path to a development checkout with that
pin. Keep `use coakka_http_runtime` in Rust. Regenerate the lockfile
with `cargo check` and commit it with the application. Upgrade the
installed SDK at the same time.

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

Keep the matching native library with your deployment on bare metal,
a VM, an edge host or in a container. Control library search paths.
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

[Sponsor CoAkka on GitHub](https://github.com/sponsors/phuong-tran).
For sponsorship or licensing inquiries contact [contact@coakka.io](mailto:contact@coakka.io).

## License

The Rust connector is under the [Apache License 2.0](https://github.com/phuong-tran/coakka-samples/blob/main/LICENSE).
The separately installed native SDK carries its own license and notices.
See [Package licensing](https://github.com/phuong-tran/coakka-samples/blob/main/docs/common/package-licensing.md).
