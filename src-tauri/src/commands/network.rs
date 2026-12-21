use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use tokio::sync::oneshot;

static REQUESTS: LazyLock<Mutex<HashMap<String, oneshot::Sender<()>>>> =
    LazyLock::new(Default::default);

#[tauri::command]
pub fn cancel_transfer(id: String) {
    if let Some(sender) = REQUESTS.lock().unwrap().remove(&id) {
        let _ = sender.send(());
    }
}

// Drop the request future even if DNS, headers or the next chunk never arrive.
pub async fn transfer<T>(
    id: String,
    work: impl std::future::Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T> {
    let (sender, receiver) = oneshot::channel();
    {
        let mut requests = REQUESTS.lock().unwrap();
        anyhow::ensure!(!requests.contains_key(&id), "Duplicate transfer");
        requests.insert(id.clone(), sender);
    }
    let result = tokio::select! {
        _ = receiver => Err(anyhow::anyhow!("Transfer cancelled")),
        result = work => result,
    };
    REQUESTS.lock().unwrap().remove(&id);
    result
}

#[test]
fn cancel_stalled_transfer() {
    tauri::async_runtime::block_on(async {
        let id = "stalled".to_owned();
        let result = transfer(id.clone(), async {
            cancel_transfer(id.clone());
            std::future::pending::<anyhow::Result<()>>().await
        }).await;
        assert!(result.is_err());
        assert!(!REQUESTS.lock().unwrap().contains_key(&id));
    });
}
