// Derived from the locked SDK archives. Each digest covers the exact file.
const LOCK: Pin = Pin { path: "pins/RUNTIME_SDK.lock.json", bytes: 3282, sha256: "d4a488f509a02309230f105e881dc895c412b2306ce8b8e81c9e4f97d548b7ab" };
const BINDINGS: Pin = Pin { path: "pins/host.rs", bytes: 210235, sha256: "0d2ebeaadbe17cb84d60fd9d2ca5d2a3d5bbc7252e64b2882667ef82fa89b0bd" };
const HEADERS: [Pin; 3] = [
    Pin { path: "include/coakka/http/host.h", bytes: 78037, sha256: "0b4c758a4f21f399c7c548e4c0bd7c157df76db577e4b61f5287991a60bd747f" },
    Pin { path: "include/coakka/http/execution.h", bytes: 3123, sha256: "46e454db60a5493a0c8f87b3c110dd543d282549905ebfc991838798172fbbf9" },
    Pin { path: "include/coakka/http/request_control.h", bytes: 2809, sha256: "9f8bcf9de3f0cdf4830b2fe75975f8ec1541794c0924e7d4a7196064cd3d219a" },
];
fn select(target: &str) -> Sdk {
    match target {
        "aarch64-apple-darwin" => Sdk {
            provider: "DEP_COAKKA_HTTP_RUNTIME_RUST_NATIVE_MACOS_AARCH64_ROOT",
            image: Pin { path: "lib/libcoakka_http_host.2.5.0.dylib", bytes: 6786392, sha256: "6cbca5c565100e4f253a9543d2c4452c5577c2848af6bb4d0bb69cd5ec2b8b9a" },
            import: None,
            manifest: Pin { path: "share/coakka-http-runtime/coakka-http-runtime.artifact.json", bytes: 325, sha256: "c8e50dc8482c6db47f80cd3b27cba0254e8e5a0bf4f617a8005dce449a90cca0" },
            aliases: &["libcoakka_http_host.dylib", "libcoakka_http_host.1.dylib"],
        },
        "x86_64-unknown-linux-gnu" => Sdk {
            provider: "DEP_COAKKA_HTTP_RUNTIME_RUST_NATIVE_LINUX_X86_64_ROOT",
            image: Pin { path: "lib/libcoakka_http_host.so.2.5.0", bytes: 10580504, sha256: "c1bba9594ac7ae3fe5e4975e5e40625c2496d07df4ab99e97cb4e31c8915de2c" },
            import: None,
            manifest: Pin { path: "share/coakka-http-runtime/coakka-http-runtime.artifact.json", bytes: 322, sha256: "b5e83cb27eb04fd095b1b803c5c947976a8048d2656bc06e63c75c2c29820939" },
            aliases: &["libcoakka_http_host.so", "libcoakka_http_host.so.1"],
        },
        "aarch64-unknown-linux-gnu" => Sdk {
            provider: "DEP_COAKKA_HTTP_RUNTIME_RUST_NATIVE_LINUX_AARCH64_ROOT",
            image: Pin { path: "lib/libcoakka_http_host.so.2.5.0", bytes: 10006624, sha256: "32e3c3b254d239b1d86c8fa461c1bc1c87857db5bd9bb050286d0ebfd1534fda" },
            import: None,
            manifest: Pin { path: "share/coakka-http-runtime/coakka-http-runtime.artifact.json", bytes: 323, sha256: "ca643bd0b5a6e6a1ce0508135f57cbfdd1eb7549636f339f31886da1e1ade59a" },
            aliases: &["libcoakka_http_host.so", "libcoakka_http_host.so.1"],
        },
        "x86_64-pc-windows-msvc" => Sdk {
            provider: "DEP_COAKKA_HTTP_RUNTIME_RUST_NATIVE_WINDOWS_X86_64_ROOT",
            image: Pin { path: "bin/coakka_http_host.dll", bytes: 8652288, sha256: "4386f0ebf5bd863a72943c43a165f7bef03e599991c51c77e58f563f1f710076" },
            import: Some(Pin { path: "lib/coakka_http_host.lib", bytes: 41918, sha256: "76f7fe9bad4b166bbfa542d4f693404c4098ebcf3caa852a6fabde61c732a405" }),
            manifest: Pin { path: "share/coakka-http-runtime/coakka-http-runtime.artifact.json", bytes: 324, sha256: "0023d876947889c241b8992d449713fe0bb64242b99ed2c5a14b8685b710ff0e" },
            aliases: &[],
        },
        "aarch64-pc-windows-msvc" => Sdk {
            provider: "DEP_COAKKA_HTTP_RUNTIME_RUST_NATIVE_WINDOWS_AARCH64_ROOT",
            image: Pin { path: "bin/coakka_http_host.dll", bytes: 6893056, sha256: "9e43422fa6d7254552a170a40f145d7996b04c35281bedeef1ea9d48ddc7bb43" },
            import: Some(Pin { path: "lib/coakka_http_host.lib", bytes: 41918, sha256: "8be482bfc95b02a4ae5ebbdc858ffd3740bf733f8dd953bd96e6be74120e7a31" }),
            manifest: Pin { path: "share/coakka-http-runtime/coakka-http-runtime.artifact.json", bytes: 325, sha256: "2e652853c7126aea050873977f0f397562c8794aba0d00017665686593f37518" },
            aliases: &[],
        },
        _ => panic!("unsupported HTTP SDK target"),
    }
}
