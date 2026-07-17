use std::sync::Arc;

use tokio::sync::Mutex;
use tokio_cron_scheduler::{Job, JobScheduler};
use uuid::Uuid;

/// Wraps tokio-cron-scheduler for the "every N minutes, re-armable" auto-
/// refresh timer — mirrors the Go version's `tea.Tick`-driven countdown, but
/// as a real background scheduler since there's no UI event loop to piggy-back on.
pub struct AutoRefreshScheduler {
    sched: JobScheduler,
    current_job: Arc<Mutex<Option<Uuid>>>,
}

impl AutoRefreshScheduler {
    pub async fn new() -> anyhow::Result<Self> {
        let sched = JobScheduler::new().await?;
        sched.start().await?;
        Ok(Self {
            sched,
            current_job: Arc::new(Mutex::new(None)),
        })
    }

    /// (Re-)arms the repeating job at the given interval, replacing any
    /// previously scheduled one.
    pub async fn set_interval<F>(&self, minutes: u32, on_tick: F) -> anyhow::Result<()>
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.clear().await?;
        let interval = std::time::Duration::from_secs(minutes.max(1) as u64 * 60);
        let job = Job::new_repeated(interval, move |_uuid, _lock| {
            on_tick();
        })?;
        let id = self.sched.add(job).await?;
        *self.current_job.lock().await = Some(id);
        Ok(())
    }

    pub async fn clear(&self) -> anyhow::Result<()> {
        let mut guard = self.current_job.lock().await;
        if let Some(id) = guard.take() {
            self.sched.remove(&id).await?;
        }
        Ok(())
    }
}
