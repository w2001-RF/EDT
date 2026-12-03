//! Cache-aside for frequent reads (calendar, annual report, absences).
//!
//! Three back ends chosen by configuration: **Redis** (several API
//! instances), **memory** with `moka` (one instance, desktop) and
//! **disabled**. Every write invalidates the whole cache: reads are cheap to
//! recompute, so a coarse rule is safer than per-key invalidation.
//!
//! The cache never fails a request: a Redis error is logged and treated as
//! a miss.

use moka::future::Cache as Moka;
use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug)]
pub struct CacheError(pub String);

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cache: {}", self.0)
    }
}

impl std::error::Error for CacheError {}

#[derive(Clone)]
pub enum Cache {
    Disabled,
    Memory(Moka<String, Arc<Vec<u8>>>),
    Redis {
        conn: ConnectionManager,
        /// Key prefix, so one Redis can serve several schools.
        prefix: String,
        ttl: Duration,
    },
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind())
    }
}

impl Cache {
    pub fn memory(ttl: Duration) -> Self {
        Self::Memory(
            Moka::builder()
                .max_capacity(1_000)
                .time_to_live(ttl)
                .build(),
        )
    }

    pub async fn redis(url: &str, prefix: &str, ttl: Duration) -> Result<Self, CacheError> {
        let client = redis::Client::open(url).map_err(|e| CacheError(e.to_string()))?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| CacheError(e.to_string()))?;
        Ok(Self::Redis {
            conn,
            prefix: prefix.to_owned(),
            ttl,
        })
    }

    /// `off` (or empty), `memory`, or a `redis://` / `rediss://` URL.
    pub async fn from_setting(setting: &str, ttl: Duration) -> Result<Self, CacheError> {
        match setting.trim() {
            "" | "off" | "none" | "disabled" => Ok(Self::Disabled),
            "memory" => Ok(Self::memory(ttl)),
            url if url.starts_with("redis://") || url.starts_with("rediss://") => {
                Self::redis(url, "edt:", ttl).await
            }
            other => Err(CacheError(format!(
                "unknown cache {other:?} (expected off, memory or a redis:// URL)"
            ))),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Memory(_) => "memory",
            Self::Redis { .. } => "redis",
        }
    }

    /// Redis keys are `{prefix}{generation}:{key}`; bumping the generation
    /// invalidates everything at once, old keys expire with their TTL.
    async fn redis_key(conn: &mut ConnectionManager, prefix: &str, key: &str) -> Option<String> {
        let generation: Option<u64> = conn
            .get(format!("{prefix}gen"))
            .await
            .map_err(|e| tracing::warn!(error = %e, "redis read failed"))
            .ok()?;
        Some(format!("{prefix}{}:{key}", generation.unwrap_or(0)))
    }

    pub async fn get(&self, key: &str) -> Option<Vec<u8>> {
        match self {
            Self::Disabled => None,
            Self::Memory(m) => m.get(key).await.map(|v| v.as_ref().clone()),
            Self::Redis { conn, prefix, .. } => {
                let mut conn = conn.clone();
                let full = Self::redis_key(&mut conn, prefix, key).await?;
                conn.get(full)
                    .await
                    .map_err(|e| tracing::warn!(error = %e, "redis read failed"))
                    .ok()
                    .flatten()
            }
        }
    }

    pub async fn set(&self, key: &str, value: Vec<u8>) {
        match self {
            Self::Disabled => {}
            Self::Memory(m) => m.insert(key.to_owned(), Arc::new(value)).await,
            Self::Redis { conn, prefix, ttl } => {
                let mut conn = conn.clone();
                let Some(full) = Self::redis_key(&mut conn, prefix, key).await else {
                    return;
                };
                let res: redis::RedisResult<()> =
                    conn.set_ex(full, value, ttl.as_secs().max(1)).await;
                if let Err(e) = res {
                    tracing::warn!(error = %e, "redis write failed");
                }
            }
        }
    }

    /// Drops every entry (called after any write).
    pub async fn invalidate_all(&self) {
        match self {
            Self::Disabled => {}
            Self::Memory(m) => {
                m.invalidate_all();
                m.run_pending_tasks().await;
            }
            Self::Redis { conn, prefix, .. } => {
                let res: redis::RedisResult<u64> =
                    conn.clone().incr(format!("{prefix}gen"), 1).await;
                if let Err(e) = res {
                    tracing::warn!(error = %e, "redis invalidation failed");
                }
            }
        }
    }

    /// Cache-aside: the cached JSON value of `key`, or `load()` stored
    /// for next time. Errors of `load` are returned and not cached.
    pub async fn json<T, E, F>(&self, key: &str, load: F) -> Result<T, E>
    where
        T: Serialize + DeserializeOwned,
        F: Future<Output = Result<T, E>>,
    {
        if let Some(bytes) = self.get(key).await
            && let Ok(value) = serde_json::from_slice(&bytes)
        {
            return Ok(value);
        }
        let value = load.await?;
        if let Ok(bytes) = serde_json::to_vec(&value) {
            self.set(key, bytes).await;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    async fn exercise(cache: Cache, expect_hits: bool) {
        cache.invalidate_all().await;
        let loads = AtomicUsize::new(0);
        let load = || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, ()>(vec![1, 2, 3])
        };
        assert_eq!(cache.json("k", load()).await, Ok(vec![1, 2, 3]));
        assert_eq!(cache.json("k", load()).await, Ok(vec![1, 2, 3]));
        assert_eq!(
            loads.load(Ordering::SeqCst),
            if expect_hits { 1 } else { 2 }
        );

        cache.invalidate_all().await;
        cache.json("k", load()).await.unwrap();
        assert_eq!(
            loads.load(Ordering::SeqCst),
            if expect_hits { 2 } else { 3 }
        );

        // Errors are not cached.
        let failed: Result<Vec<u8>, &str> = cache.json("bad", async { Err("boom") }).await;
        assert_eq!(failed, Err("boom"));
        assert_eq!(cache.get("bad").await, None);
    }

    #[tokio::test]
    async fn memory_cache_hits_and_invalidates() {
        exercise(Cache::memory(Duration::from_secs(60)), true).await;
    }

    #[tokio::test]
    async fn disabled_cache_always_loads() {
        exercise(Cache::Disabled, false).await;
    }

    #[tokio::test]
    async fn redis_cache_if_configured() {
        match std::env::var("EDT_TEST_REDIS_URL") {
            Ok(url) => {
                let cache = Cache::redis(&url, "edt-test:", Duration::from_secs(60))
                    .await
                    .unwrap();
                exercise(cache, true).await;
            }
            Err(_) => eprintln!("EDT_TEST_REDIS_URL not set: Redis test skipped"),
        }
    }

    #[tokio::test]
    async fn settings_are_parsed() {
        let ttl = Duration::from_secs(1);
        assert_eq!(
            Cache::from_setting("off", ttl).await.unwrap().kind(),
            "disabled"
        );
        assert_eq!(
            Cache::from_setting("memory", ttl).await.unwrap().kind(),
            "memory"
        );
        assert!(Cache::from_setting("memcached://x", ttl).await.is_err());
    }
}
