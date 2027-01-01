//! CLI availability without network access.
#[test]
fn upgrade_is_a_builtin_command() {
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_memhub-mcp"))
        .args(["upgrade", "--help"])
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}
