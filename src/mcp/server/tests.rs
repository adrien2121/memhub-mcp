//! Worker scheduling and result encoding.
use super::*;
use crate::adapters::sqlite::SqliteStore;

/// Reports whether encoding runs on the service thread while its slot is held.
struct Probe(std::thread::ThreadId, Arc<Semaphore>);

impl Serialize for Probe {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let same_thread = std::thread::current().id() == self.0;
        serializer.serialize_bool(same_thread && self.1.available_permits() == READ_POOL - 1)
    }
}

#[tokio::test]
async fn encoding_holds_worker_until_complete() -> Result<()> {
    // Given a server without other requests.
    let store = Arc::new(SqliteStore::open_with_tokenizer(":memory:".as_ref(), "porter unicode61")?);
    let server = MemoryServer::new(
        Arc::new(NoteService::new(store.clone(), None, None)),
        Arc::new(SearchService::new(store.clone(), None)),
        Arc::new(ReembedService::new(store, None, None)),
    );
    let workers = server.workers.clone();

    // When a result observes its own encoding.
    let output = server.call(move || Ok(Probe(std::thread::current().id(), workers))).await;

    // Then the service worker encoded it and released the slot afterwards.
    assert_eq!(output.content[0].as_text().map(|t| t.text.as_str()), Some("true"));
    assert_eq!(server.workers.available_permits(), READ_POOL);
    Ok(())
}
