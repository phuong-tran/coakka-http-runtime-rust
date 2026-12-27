use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=COAKKA_HTTP_SDK");
    for input in ["build.rs", "sdk.py", "bindings.h"] {
        println!("cargo:rerun-if-changed={input}");
    }
    let status = Command::new("python3")
        .args(["-I", "-B", "sdk.py"])
        .status()
        .expect("Python 3 is required to check the HTTP SDK lock");
    assert!(
        status.success(),
        "HTTP SDK admission or binding generation failed"
    );
}
