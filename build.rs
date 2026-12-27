//! Verify the exact HTTP SDK before exposing a native search path to Cargo.
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

struct Pin {
    path: &'static str,
    bytes: u64,
    sha256: &'static str,
}

struct Sdk {
    provider: &'static str,
    image: Pin,
    import: Option<Pin>,
    manifest: Pin,
    aliases: &'static [&'static str],
}

include!("pins/sdk.rs");

fn display(path: &Path) -> &str {
    let value = path.to_str().expect("HTTP SDK path must be Unicode");
    assert!(!value.contains(['\r', '\n']), "invalid HTTP SDK path");
    value
}

// Bound the read by the sealed length. When copying, hash the exact chunks
// written into Cargo's private output, never a later re-open of the source.
fn verify(input: &Path, pin: &Pin, mut output: impl Write) {
    println!("cargo:rerun-if-changed={}", display(input));
    let file = File::open(input).unwrap_or_else(|e| panic!("missing {}: {e}", pin.path));
    let metadata = file.metadata().expect("HTTP SDK file metadata");
    assert!(
        metadata.is_file() && metadata.len() == pin.bytes,
        "HTTP SDK length mismatch for {}",
        pin.path
    );
    let mut source = file.take(pin.bytes + 1);
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut buffer = [0u8; 65536];
    loop {
        let count = source.read(&mut buffer).expect("HTTP SDK read");
        if count == 0 {
            break;
        }
        total += count as u64;
        hash.update(&buffer[..count]);
        output.write_all(&buffer[..count]).expect("HTTP SDK copy");
    }
    assert!(
        total == pin.bytes && format!("{:x}", hash.finalize()) == pin.sha256,
        "HTTP SDK hash mismatch for {}",
        pin.path
    );
}

fn check(root: &Path, pin: &Pin) {
    verify(&root.join(pin.path), pin, io::sink());
}

fn remove_previous(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
    }
}

fn copy_verified(from: &Path, pin: &Pin, out: &Path) {
    remove_previous(out);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .expect("create HTTP SDK output");
    verify(&from.join(pin.path), pin, file);
}

fn main() {
    println!("cargo:rerun-if-env-changed=COAKKA_HTTP_SDK");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=pins/sdk.rs");
    let host = env::var("HOST").expect("Cargo host");
    let target = env::var("TARGET").expect("Cargo target");
    assert!(
        host == target || (host == "x86_64-pc-windows-msvc" && target == "aarch64-pc-windows-msvc"),
        "unsupported HTTP cross-build"
    );
    let sdk = select(&target);
    let manual = env::var_os("COAKKA_HTTP_SDK");
    let root = manual
        .as_ref()
        .cloned()
        .or_else(|| env::var_os(sdk.provider))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .expect("missing HTTP SDK for the selected target");
    let root = root.canonicalize().expect("invalid HTTP SDK directory");
    let source = Path::new(".");
    check(source, &LOCK);
    for header in &HEADERS {
        check(&root, header);
    }
    if manual.is_some() {
        check(&root, &sdk.manifest);
        for alias in sdk.aliases {
            verify(&root.join("lib").join(alias), &sdk.image, io::sink());
        }
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output"));
    let lib = output.join("lib");
    fs::create_dir_all(&lib).expect("create HTTP SDK directory");
    let name = Path::new(sdk.image.path).file_name().unwrap();
    let image = lib.join(name);
    copy_verified(source, &BINDINGS, &output.join("host.rs"));
    copy_verified(&root, &sdk.image, &image);
    if let Some(import) = sdk.import {
        copy_verified(&root, &import, &lib.join("coakka_http_host.lib"));
    }

    // On Unix the linker and the system loader request different names.
    // Both aliases remain relative to the verified copy in this build.
    #[cfg(unix)]
    for alias in sdk.aliases {
        let path = lib.join(alias);
        remove_previous(&path);
        std::os::unix::fs::symlink(name, path).expect("HTTP SDK alias");
    }
    println!("cargo:rustc-link-search=native={}", display(&lib));
    println!("cargo:rustc-link-lib=dylib=coakka_http_host");
    println!("cargo:rustc-env=HTTP_TEST_LINK_LOCAL=1");
    println!(
        "cargo:rustc-env=HTTP_TEST_IMAGE_SHA256={}",
        sdk.image.sha256
    );
}
