//! Integration tests against a real Redis. Skipped without REDIS_TEST_URL.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ferris_cache::{Cache, CacheError, data_key};

fn redis_url() -> String {
    std::env::var("REDIS_TEST_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".to_string())
}

#[tokio::test]
async fn get_or_load_is_single_flight_and_invalidatable() {
    let Ok(cache) = Cache::connect(&redis_url()).await else {
        eprintln!("redis not reachable; skipping cache integration test");
        return;
    };

    let key = data_key("test", &["singleflight"]);
    cache.invalidate(&key).await.unwrap();

    let loads = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..10 {
        let cache = cache.clone();
        let key = key.clone();
        let loads = loads.clone();
        handles.push(tokio::spawn(async move {
            cache
                .get_or_load(&key, Duration::from_secs(30), move || async move {
                    loads.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    Ok::<i32, CacheError>(42)
                })
                .await
                .unwrap()
        }));
    }
    for h in handles {
        assert_eq!(h.await.unwrap(), 42);
    }
    assert_eq!(
        loads.load(Ordering::SeqCst),
        1,
        "loader must run once per key"
    );

    // invalidate forces a reload
    cache.invalidate(&key).await.unwrap();
    let value = cache
        .get_or_load(&key, Duration::from_secs(30), || async {
            Ok::<i32, CacheError>(7)
        })
        .await
        .unwrap();
    assert_eq!(value, 7);

    let raw = cache.get_raw(&key).await.unwrap();
    assert_eq!(raw.as_deref(), Some("7"));
    cache.invalidate(&key).await.unwrap();
}
