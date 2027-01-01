//! Build a fresh evaluation database with pre-limit notes, preserving links and chunk boundaries.

use memhub_mcp::{app::chunk, app::embed_worker, config::Config, domain::NewNote, wiring};
use std::io::{self, BufRead};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;
    std::fs::File::create_new(&config.db_path)?;
    let store = wiring::store(&config)?;
    let embedder = wiring::embedder(&config)?;
    let tokenizer = embed_worker::lock(&embedder).tokenizer();
    for line in io::stdin().lock().lines() {
        let note: NewNote = serde_json::from_str(&line?)?;
        let chunks = chunk::split(&note.body, tokenizer.as_ref())?;
        println!("{}", store.create(&note, &chunks, false)?.id);
    }
    Ok(())
}
