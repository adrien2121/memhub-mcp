//! Tests for Copilot CLI registration, using a temp home and no client CLI.

use std::fs;
use std::io::Result;

use serde_json::{Value, json};

use super::Outcome;
use super::overrides::Overrides;
use super::tests::register_all;

/// Proves Copilot CLI gets `~/.copilot/mcp-config.json` with a `type: local` entry.
#[test]
fn copilot_uses_local_entry() -> Result<()> {
    let home = std::env::temp_dir().join(format!("memhub-mcp_copilot_{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(home.join(".copilot"))?;
    let results = register_all(&home, &Overrides::new(), &mut |_, _| None);
    let found = results.iter().find(|(c, _)| *c == "Copilot CLI").map(|(_, o)| o);
    assert_eq!(found, Some(&Outcome::Registered));
    let v: Value = serde_json::from_str(&fs::read_to_string(home.join(".copilot/mcp-config.json"))?)?;
    let entry = json!({ "type": "local", "command": "/abs/memhub-mcp", "tools": ["*"] });
    assert_eq!(v, json!({ "mcpServers": { "memhub-mcp": entry } }));
    Ok(())
}
