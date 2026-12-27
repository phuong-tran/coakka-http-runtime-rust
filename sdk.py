"""Build the Rust projection from the installed, locked host SDK."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
# The Cargo input carries both pins together. Never substitute a
# checkout verifier or a different lock for a partial packaged input.
if HERE.parts[-2:] == ("connectors", "rust") and not (HERE / "Cargo.toml.orig").exists():
    LOCK = HERE.parents[1] / "RUNTIME_SDK.lock.json"
    CHECKER = HERE.parents[1] / "packaging" / "registry" / "native_pin.py"
else:
    LOCK = HERE / "pins" / "RUNTIME_SDK.lock.json"
    CHECKER = HERE / "pins" / "native_pin.py"
if not CHECKER.is_file() or not LOCK.is_file():
    raise FileNotFoundError("Incomplete Rust package. Both SDK pins and their verifier are required.")
sys.path.insert(0, str(CHECKER.parent))
from native_pin import METADATA, read_sdk_lock  # noqa: E402

TARGETS = {
    "linux-aarch64",
    "linux-x86_64",
    "macos-aarch64",
    "windows-aarch64",
    "windows-x86_64",
}


def verify(path, digest):
    print(f"cargo:rerun-if-changed={path}")
    checksum = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(65536), b""):
            checksum.update(chunk)
    if checksum.hexdigest() != digest:
        raise ValueError(f"HTTP SDK hash mismatch for {path.name}")


def build():
    host, target_triple = os.environ["HOST"], os.environ["TARGET"]
    clang_target = []
    if host != target_triple:
        # Cargo runs this script on the build machine. The headers and the
        # imported library must describe the target, even under cross build.
        if (host, target_triple) != ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"):
            raise ValueError("Unsupported target for HTTP binding generation")
        clang_target = [f"--target={target_triple}"]
    if not os.environ.get("COAKKA_HTTP_SDK"):
        raise ValueError("Set COAKKA_HTTP_SDK to the installed host SDK directory")
    sdk = Path(os.environ["COAKKA_HTTP_SDK"]).resolve(strict=True)
    target = f"{os.environ['CARGO_CFG_TARGET_OS']}-{os.environ['CARGO_CFG_TARGET_ARCH']}"
    if clang_target and target != "windows-aarch64":
        raise ValueError("Inconsistent Windows ARM64 target")
    print(f"cargo:rerun-if-changed={CHECKER}")
    print(f"cargo:rerun-if-changed={LOCK}")
    lock = read_sdk_lock(LOCK, os.environ["CARGO_PKG_VERSION"], TARGETS)
    images = {row["artifact"]["target"]: row["artifact"] for row in lock["artifacts"]}
    image = images[target]
    metadata = sdk / METADATA
    print(f"cargo:rerun-if-changed={metadata}")
    if json.loads(metadata.read_bytes()) != image:
        raise ValueError(f"HTTP SDK manifest differs from the lock for {target}")
    for name, digest in lock["headers_sha256"].items():
        verify(sdk / "include" / "coakka" / "http" / name, digest)

    lib = sdk / "lib"
    if target.startswith("windows-"):
        verify(sdk / "bin" / image["file"], image["sha256"])
    else:
        verify(lib / image["file"], image["sha256"])
        # The linker and loader may use different SDK aliases.
        aliases = (
            ("so", "so.1") if target.startswith("linux-") else ("dylib", "1.dylib")
        )
        for suffix in aliases:
            alias = lib / f"libcoakka_http_host.{suffix}"
            print(f"cargo:rerun-if-changed={alias}")
            if not alias.samefile(lib / image["file"]):
                verify(alias, image["sha256"])

    # Only the public HTTP host namespace and its transitive types cross.
    subprocess.run(
        [
            "bindgen",
            "bindings.h",
            "--rust-target",
            "1.77",
            "--allowlist-function",
            "coakka_http_host_.*",
            "--allowlist-var",
            "RUST_HTTP_.*",
            "--no-doc-comments",
            "--with-derive-default",
            "--output",
            str(Path(os.environ["OUT_DIR"]) / "host.rs"),
            "--",
            *clang_target,
            f"-I{sdk / 'include'}",
        ],
        check=True,
    )
    print(f"cargo:rustc-link-search=native={lib}")
    print("cargo:rustc-link-lib=dylib=coakka_http_host")
    print(f"cargo:rustc-env=HTTP_TEST_IMAGE_SHA256={image['sha256']}")


if __name__ == "__main__":
    build()
