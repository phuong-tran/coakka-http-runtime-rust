//! Linux qualification only. Check the running test image independently of
//! the build inputs and loader search path. No inspection in the connector.
#[cfg(target_os = "linux")]
#[test]
fn admitted_image_is_actually_loaded() {
    use std::collections::BTreeSet;
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;
    use std::process::Command;

    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    let images: BTreeSet<_> = maps
        .lines()
        .filter(|line| line.contains("/libcoakka_http_host.so"))
        .map(|line| {
            let path = PathBuf::from(&line[line.find('/').unwrap()..]);
            let inode = line
                .split_whitespace()
                .nth(4)
                .unwrap()
                .parse::<u64>()
                .unwrap();
            assert_eq!(path.metadata().unwrap().ino(), inode);
            path
        })
        .collect();
    assert_eq!(images.len(), 1, "{images:?}");
    let image = images.first().unwrap();
    // Registry builds link the validated copy under Cargo's target tree.
    // Checkout builds continue to link the explicitly selected SDK.
    let root = if option_env!("HTTP_TEST_LINK_LOCAL").is_some() {
        PathBuf::from(env!("OUT_DIR"))
    } else {
        PathBuf::from(std::env::var_os("COAKKA_HTTP_SDK").unwrap())
    };
    let expected = root
        .join("lib/libcoakka_http_host.so")
        .canonicalize()
        .unwrap();
    assert_eq!(image, &expected);
    let output = Command::new("sha256sum").arg(image).output().unwrap();
    assert!(output.status.success());
    let digest = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        digest.split_whitespace().next().unwrap(),
        env!("HTTP_TEST_IMAGE_SHA256")
    );
    eprintln!("loaded {digest}");
}
