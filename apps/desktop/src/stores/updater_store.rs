use std::path::PathBuf;
use std::time::Duration;

use gpui::{App, Global, Task};
use gpui_tokio::Tokio;
use mutualzz_client::updater::download::DownloadProgress;
use mutualzz_client::updater::{DownloadTarget, UpdateCheck};
use mutualzz_i18n::t_args;

use crate::main_process::{updater, windows};

const CHECK_INTERVAL: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(5 * 60)
} else {
    Duration::from_secs(60 * 60)
};

const BYTES_PER_MEGABYTE: f64 = 1_048_576.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdaterStage {
    #[default]
    Idle,
    Checking,
    Downloading,
    Ready,
    Restarting,
    Error,
}

impl UpdaterStage {
    fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading | Self::Ready | Self::Restarting
        )
    }
}

#[derive(Default)]
pub struct UpdaterStore {
    pub stage: UpdaterStage,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub bytes_per_second: f64,
    pub error: Option<String>,
    pub has_update: bool,
    pub update_version: Option<String>,
    pub update_file_path: Option<PathBuf>,
    pub pending_updater_version: Option<String>,
    auto_check_task: Option<Task<()>>,
}

impl Global for UpdaterStore {}

impl UpdaterStore {
    pub fn progress(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        self.downloaded_bytes as f64 / self.total_bytes as f64
    }

    pub fn progress_label(&self) -> String {
        let megabytes = |bytes: u64| format!("{:.1}", bytes as f64 / BYTES_PER_MEGABYTE);
        match self.stage {
            UpdaterStage::Downloading if self.total_bytes > 0 => {
                let percent = (self.progress() * 100.0).round() as u64;
                let eta = if self.bytes_per_second > 0.0 {
                    format_eta(
                        self.total_bytes.saturating_sub(self.downloaded_bytes) as f64
                            / self.bytes_per_second,
                    )
                } else {
                    String::new()
                };
                let eta = if eta.is_empty() {
                    eta
                } else {
                    format!(" · {eta}")
                };
                t_args(
                    "common:updater.downloadProgress",
                    &[
                        ("pct", &percent),
                        ("downloaded", &megabytes(self.downloaded_bytes)),
                        ("total", &megabytes(self.total_bytes)),
                        ("eta", &eta),
                    ],
                )
            }
            UpdaterStage::Downloading => t_args(
                "common:updater.downloadedOnly",
                &[("downloaded", &megabytes(self.downloaded_bytes))],
            ),
            UpdaterStage::Ready => match &self.update_version {
                Some(version) => t_args("common:updater.updateReady", &[("version", version)]),
                None => String::new(),
            },
            UpdaterStage::Restarting => mutualzz_i18n::t("common:updater.restarting"),
            _ => String::new(),
        }
    }

    fn log_state(&self) {
        if cfg!(debug_assertions) {
            eprintln!(
                "updater: stage={:?} label={:?} has_update={} version={:?} file={:?} updater={:?} error={:?}",
                self.stage,
                self.progress_label(),
                self.has_update,
                self.update_version,
                self.update_file_path,
                self.pending_updater_version,
                self.error
            );
        }
    }

    fn clear_pending_update(&mut self) {
        self.has_update = false;
        self.update_version = None;
        self.update_file_path = None;
        self.pending_updater_version = None;
        self.downloaded_bytes = 0;
        self.total_bytes = 0;
        self.bytes_per_second = 0.0;
    }
}

fn format_eta(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    if seconds < 60 {
        return t_args("common:updater.etaSeconds", &[("seconds", &seconds)]);
    }
    if seconds < 3600 {
        return t_args(
            "common:updater.etaMinutesSeconds",
            &[("minutes", &(seconds / 60)), ("seconds", &(seconds % 60))],
        );
    }
    t_args(
        "common:updater.etaHoursMinutes",
        &[
            ("hours", &(seconds / 3600)),
            ("minutes", &(seconds % 3600 / 60)),
        ],
    )
}

fn changed(cx: &mut App) {
    cx.global::<UpdaterStore>().log_state();
    cx.refresh_windows();
}

fn is_enabled() -> bool {
    if cfg!(debug_assertions) {
        return std::env::var_os("MUTUALZZ_UPDATE_MANIFEST_URL").is_some();
    }
    updater::updater_path().is_some_and(|path| path.is_file())
}

pub fn init(cx: &mut App) {
    if !is_enabled() {
        return;
    }
    cx.set_global(UpdaterStore::default());
    start_auto_checker(cx);
}

pub fn store(cx: &App) -> Option<&UpdaterStore> {
    cx.try_global::<UpdaterStore>()
}

pub fn start_auto_checker(cx: &mut App) {
    if !cx.has_global::<UpdaterStore>() {
        return;
    }
    let task = cx.spawn(async move |cx| {
        loop {
            cx.update(check_for_updates);
            cx.background_executor().timer(CHECK_INTERVAL).await;
        }
    });
    cx.global_mut::<UpdaterStore>().auto_check_task = Some(task);
}

pub fn check_for_updates(cx: &mut App) {
    if !cx.has_global::<UpdaterStore>() {
        return;
    }
    let store = cx.global_mut::<UpdaterStore>();
    if store.stage.is_busy() {
        return;
    }
    store.stage = UpdaterStage::Checking;
    store.error = None;
    changed(cx);

    let check = Tokio::spawn_result(cx, updater::check_for_update());
    cx.spawn(async move |cx| {
        let result = check.await;
        cx.update(|cx| apply_check(result, cx));
    })
    .detach();
}

fn apply_check(result: anyhow::Result<UpdateCheck>, cx: &mut App) {
    match result {
        Ok(UpdateCheck::UpToDate) => {
            let store = cx.global_mut::<UpdaterStore>();
            store.clear_pending_update();
            store.stage = UpdaterStage::Idle;
            changed(cx);
        }
        Ok(UpdateCheck::Available {
            version,
            target,
            updater_version,
        }) => {
            let store = cx.global_mut::<UpdaterStore>();
            store.has_update = true;
            store.update_version = Some(version.clone());
            store.update_file_path = None;
            store.pending_updater_version = updater_version;
            store.downloaded_bytes = 0;
            store.total_bytes = 0;
            store.bytes_per_second = 0.0;
            store.stage = UpdaterStage::Downloading;
            changed(cx);
            start_download(target, version, cx);
        }
        Err(error) => fail(error, cx),
    }
}

fn start_download(target: DownloadTarget, version: String, cx: &mut App) {
    let (progress_sender, mut progress_receiver) = tokio::sync::mpsc::unbounded_channel();
    let download = Tokio::spawn_result(cx, async move {
        updater::download_update(&target, &version, move |progress| {
            let _ = progress_sender.send(progress);
        })
        .await
    });
    cx.spawn(async move |cx| {
        while let Some(progress) = progress_receiver.recv().await {
            cx.update(|cx| apply_progress(progress, cx));
        }
        let result = download.await;
        cx.update(|cx| finish_download(result, cx));
    })
    .detach();
}

fn apply_progress(progress: DownloadProgress, cx: &mut App) {
    let store = cx.global_mut::<UpdaterStore>();
    store.downloaded_bytes = progress.downloaded;
    store.total_bytes = progress.total;
    store.bytes_per_second = progress.bytes_per_second;
    changed(cx);
}

fn finish_download(result: anyhow::Result<PathBuf>, cx: &mut App) {
    match result {
        Ok(path) => {
            let store = cx.global_mut::<UpdaterStore>();
            store.update_file_path = Some(path);
            store.stage = UpdaterStage::Ready;
            changed(cx);
        }
        Err(error) => fail(error, cx),
    }
}

pub fn restart_for_update(cx: &mut App) {
    let Some(store) = cx.try_global::<UpdaterStore>() else {
        return;
    };
    if store.stage != UpdaterStage::Ready {
        return;
    }
    let (Some(update_path), Some(version)) =
        (store.update_file_path.clone(), store.update_version.clone())
    else {
        eprintln!("updater: no update file path or version, cannot restart");
        return;
    };
    let updater_version = store.pending_updater_version.clone();
    windows::quit_for_restart(
        move |cx| {
            let store = cx.global_mut::<UpdaterStore>();
            store.stage = UpdaterStage::Restarting;
            store.has_update = false;
            changed(cx);
            match updater::restart_for_update(&update_path, &version, updater_version.as_deref()) {
                Ok(()) => true,
                Err(error) => {
                    eprintln!("restart for update failed: {error:#}");
                    let store = cx.global_mut::<UpdaterStore>();
                    store.stage = UpdaterStage::Error;
                    store.error = Some(format!("{error:#}"));
                    changed(cx);
                    false
                }
            }
        },
        cx,
    );
}

fn fail(error: anyhow::Error, cx: &mut App) {
    eprintln!("update check failed: {error:#}");
    let store = cx.global_mut::<UpdaterStore>();
    store.clear_pending_update();
    store.stage = UpdaterStage::Error;
    store.error = Some(format!("{error:#}"));
    changed(cx);
}

#[cfg(test)]
mod tests {
    use super::{UpdaterStage, UpdaterStore};

    #[test]
    fn busy_stages_block_a_new_check() {
        assert!(!UpdaterStage::Idle.is_busy());
        assert!(!UpdaterStage::Error.is_busy());
        assert!(UpdaterStage::Checking.is_busy());
        assert!(UpdaterStage::Downloading.is_busy());
        assert!(UpdaterStage::Ready.is_busy());
        assert!(UpdaterStage::Restarting.is_busy());
    }

    #[test]
    fn progress_is_zero_without_a_total() {
        let store = UpdaterStore {
            downloaded_bytes: 500,
            ..UpdaterStore::default()
        };
        assert_eq!(store.progress(), 0.0);
        let store = UpdaterStore {
            downloaded_bytes: 250,
            total_bytes: 1000,
            ..UpdaterStore::default()
        };
        assert!((store.progress() - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn clearing_resets_the_pending_update() {
        let mut store = UpdaterStore {
            has_update: true,
            update_version: Some("7.0.1".to_owned()),
            downloaded_bytes: 10,
            total_bytes: 20,
            bytes_per_second: 5.0,
            ..UpdaterStore::default()
        };
        store.clear_pending_update();
        assert!(!store.has_update);
        assert!(store.update_version.is_none());
        assert_eq!(store.downloaded_bytes, 0);
        assert_eq!(store.total_bytes, 0);
        assert_eq!(store.bytes_per_second, 0.0);
    }
}
