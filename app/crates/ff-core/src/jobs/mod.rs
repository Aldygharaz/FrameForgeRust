use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use indexmap::IndexMap;
use tokio::sync::{mpsc, Mutex, Notify, RwLock};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, ErrorCode};
use crate::exec::{run_streaming, ProgressTick, RunError};
use crate::plan::{build_plan, BuiltPlan, PlanCtx};
use crate::profiles::ProfileRegistry;
use crate::types::{
    AppSettings, ExportSettings, FileEntry, Job, JobState, ToolsStatus, ValidationResult,
};
use crate::validate::validate_output;

pub type JobEmitter = Arc<dyn Fn(&Job) + Send + Sync>;

struct ActiveJobGuard {
    active: Arc<AtomicUsize>,
    notify: Arc<Notify>,
}

impl Drop for ActiveJobGuard {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::SeqCst);
        self.notify.notify_waiters();
    }
}

pub struct JobManager {
    pub jobs: Arc<RwLock<IndexMap<String, Job>>>,
    plans: Arc<Mutex<HashMap<String, BuiltPlan>>>,
    tx: mpsc::Sender<String>,
    rx: Arc<std::sync::Mutex<Option<mpsc::Receiver<String>>>>,
    cancels: Arc<Mutex<HashMap<String, CancellationToken>>>,
    active_jobs: Arc<AtomicUsize>,
    max_concurrent: Arc<AtomicUsize>,
    notify: Arc<Notify>,
    emit: JobEmitter,
    ffmpeg_path: Arc<std::sync::RwLock<PathBuf>>,
    ffprobe_path: Arc<std::sync::RwLock<PathBuf>>,
    tools: Arc<std::sync::RwLock<Option<ToolsStatus>>>,
    app_settings: Arc<std::sync::RwLock<AppSettings>>,
    cache_jobs_dir: PathBuf,
}

impl JobManager {
    pub fn new(
        max_concurrent: usize,
        ffmpeg_path: PathBuf,
        ffprobe_path: PathBuf,
        cache_jobs_dir: PathBuf,
        emit: JobEmitter,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<String>(256);
        let jobs = Arc::new(RwLock::new(IndexMap::new()));
        let plans = Arc::new(Mutex::new(HashMap::new()));
        let cancels = Arc::new(Mutex::new(HashMap::new()));
        let active_jobs = Arc::new(AtomicUsize::new(0));
        let max_concurrent_atomic = Arc::new(AtomicUsize::new(max_concurrent.max(1)));
        let notify = Arc::new(Notify::new());
        let rx_holder = Arc::new(std::sync::Mutex::new(Some(rx)));
        let ffmpeg_arc = Arc::new(std::sync::RwLock::new(ffmpeg_path));
        let ffprobe_arc = Arc::new(std::sync::RwLock::new(ffprobe_path));
        let tools_arc = Arc::new(std::sync::RwLock::new(None));
        let app_settings_arc = Arc::new(std::sync::RwLock::new(AppSettings::default()));

        // If a Tokio runtime is already available on the current thread, start worker immediately.
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            if let Ok(mut guard) = rx_holder.lock() {
                if let Some(mut rx_taken) = guard.take() {
                    let jobs_clone = jobs.clone();
                    let plans_clone = plans.clone();
                    let cancels_clone = cancels.clone();
                    let active_clone = active_jobs.clone();
                    let max_clone = max_concurrent_atomic.clone();
                    let notify_clone = notify.clone();
                    let emit_clone = emit.clone();
                    let ffmpeg_clone = ffmpeg_arc.clone();
                    let ffprobe_clone = ffprobe_arc.clone();
                    let app_settings_clone = app_settings_arc.clone();
                    let cache_dir_clone = cache_jobs_dir.clone();

                    handle.spawn(async move {
                        Self::dispatcher_loop(
                            &mut rx_taken,
                            active_clone,
                            max_clone,
                            notify_clone,
                            jobs_clone,
                            plans_clone,
                            cancels_clone,
                            ffmpeg_clone,
                            ffprobe_clone,
                            app_settings_clone,
                            cache_dir_clone,
                            emit_clone,
                        )
                        .await;
                    });
                }
            }
        }

        Self {
            jobs,
            plans,
            tx,
            rx: rx_holder,
            cancels,
            active_jobs,
            max_concurrent: max_concurrent_atomic,
            notify,
            emit,
            ffmpeg_path: ffmpeg_arc,
            ffprobe_path: ffprobe_arc,
            tools: tools_arc,
            app_settings: app_settings_arc,
            cache_jobs_dir,
        }
    }

    pub fn set_tools(&self, tools: ToolsStatus) {
        if let (Some(f), Some(p)) = (tools.ffmpeg_path(), tools.ffprobe_path()) {
            self.set_tool_paths(f, p);
        }
        if let Ok(mut lock) = self.tools.write() {
            *lock = Some(tools);
        }
    }

    pub fn get_tools(&self) -> Option<ToolsStatus> {
        self.tools.read().ok().and_then(|t| t.clone())
    }

    pub async fn get_built_plan(&self, id: &str) -> Option<BuiltPlan> {
        self.plans.lock().await.get(id).cloned()
    }

    pub fn set_tool_paths(&self, ffmpeg: PathBuf, ffprobe: PathBuf) {
        if let Ok(mut lock) = self.ffmpeg_path.write() {
            *lock = ffmpeg;
        }
        if let Ok(mut lock) = self.ffprobe_path.write() {
            *lock = ffprobe;
        }
    }

    pub fn get_tool_paths(&self) -> (PathBuf, PathBuf) {
        let f = self
            .ffmpeg_path
            .read()
            .map(|p| p.clone())
            .unwrap_or_default();
        let p = self
            .ffprobe_path
            .read()
            .map(|p| p.clone())
            .unwrap_or_default();
        (f, p)
    }

    pub fn set_app_settings(&self, settings: AppSettings) {
        if let Ok(mut lock) = self.app_settings.write() {
            *lock = settings;
        }
    }

    pub fn get_app_settings(&self) -> AppSettings {
        self.app_settings
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn set_max_concurrent(&self, max: usize) {
        self.max_concurrent.store(max.max(1), Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn ensure_worker_started(&self) {
        if let Ok(mut guard) = self.rx.lock() {
            if let Some(mut rx_taken) = guard.take() {
                let jobs_clone = self.jobs.clone();
                let plans_clone = self.plans.clone();
                let cancels_clone = self.cancels.clone();
                let active_clone = self.active_jobs.clone();
                let max_clone = self.max_concurrent.clone();
                let notify_clone = self.notify.clone();
                let emit_clone = self.emit.clone();
                let ffmpeg_clone = self.ffmpeg_path.clone();
                let ffprobe_clone = self.ffprobe_path.clone();
                let app_settings_clone = self.app_settings.clone();
                let cache_dir_clone = self.cache_jobs_dir.clone();

                tokio::spawn(async move {
                    Self::dispatcher_loop(
                        &mut rx_taken,
                        active_clone,
                        max_clone,
                        notify_clone,
                        jobs_clone,
                        plans_clone,
                        cancels_clone,
                        ffmpeg_clone,
                        ffprobe_clone,
                        app_settings_clone,
                        cache_dir_clone,
                        emit_clone,
                    )
                    .await;
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn dispatcher_loop(
        rx: &mut mpsc::Receiver<String>,
        active_jobs: Arc<AtomicUsize>,
        max_concurrent: Arc<AtomicUsize>,
        notify: Arc<Notify>,
        jobs: Arc<RwLock<IndexMap<String, Job>>>,
        plans: Arc<Mutex<HashMap<String, BuiltPlan>>>,
        cancels: Arc<Mutex<HashMap<String, CancellationToken>>>,
        ffmpeg: Arc<std::sync::RwLock<PathBuf>>,
        ffprobe: Arc<std::sync::RwLock<PathBuf>>,
        app_settings: Arc<std::sync::RwLock<AppSettings>>,
        cache_dir: PathBuf,
        emit: JobEmitter,
    ) {
        while let Some(job_id) = rx.recv().await {
            loop {
                // Register waiter before loading counters to avoid lost wakeups (E16)
                let notified = notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();

                let cur = active_jobs.load(Ordering::SeqCst);
                let max = max_concurrent.load(Ordering::SeqCst);
                if cur < max {
                    if active_jobs
                        .compare_exchange(cur, cur + 1, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                    {
                        break;
                    }
                } else {
                    notified.await;
                }
            }

            let _guard = ActiveJobGuard {
                active: active_jobs.clone(),
                notify: notify.clone(),
            };

            let jobs_ref = jobs.clone();
            let plans_ref = plans.clone();
            let cancels_ref = cancels.clone();
            let emit_ref = emit.clone();
            let ffmpeg_ref = ffmpeg.read().map(|p| p.clone()).unwrap_or_default();
            let ffprobe_ref = ffprobe.read().map(|p| p.clone()).unwrap_or_default();
            let app_settings_ref = app_settings.read().map(|s| s.clone()).unwrap_or_default();
            let cache_dir_ref = cache_dir.clone();

            tokio::spawn(async move {
                let _job_guard = _guard; // drops on function exit
                Self::run_job(
                    job_id,
                    jobs_ref,
                    plans_ref,
                    cancels_ref,
                    ffmpeg_ref,
                    ffprobe_ref,
                    app_settings_ref,
                    cache_dir_ref,
                    emit_ref,
                )
                .await;
            });
        }
    }

    pub async fn enqueue(
        &self,
        file: &FileEntry,
        profile_registry: &ProfileRegistry,
        settings: ExportSettings,
    ) -> Result<Job, AppError> {
        self.enqueue_with_preview(file, profile_registry, settings, None, None)
            .await
    }

    pub async fn enqueue_with_preview(
        &self,
        file: &FileEntry,
        profile_registry: &ProfileRegistry,
        settings: ExportSettings,
        preview_hash: Option<&str>,
        app_settings: Option<&crate::types::AppSettings>,
    ) -> Result<Job, AppError> {
        self.enqueue_with_tools(
            file,
            profile_registry,
            settings,
            None,
            preview_hash,
            app_settings,
        )
        .await
    }

    pub async fn enqueue_with_tools(
        &self,
        file: &FileEntry,
        profile_registry: &ProfileRegistry,
        settings: ExportSettings,
        tools_override: Option<&ToolsStatus>,
        preview_hash: Option<&str>,
        app_settings: Option<&crate::types::AppSettings>,
    ) -> Result<Job, AppError> {
        self.ensure_worker_started();
        let profile = profile_registry
            .get_profile(&settings.profile_id)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::ProfileInvalid,
                    "Destination profile not found.",
                    Some(settings.profile_id.clone()),
                )
            })?;

        // Collect reserved output paths from existing queued/running jobs
        let reserved_paths: HashSet<PathBuf> = {
            let guard = self.jobs.read().await;
            guard
                .values()
                .filter(|j| {
                    matches!(
                        j.state,
                        JobState::Queued
                            | JobState::Preparing
                            | JobState::Encoding
                            | JobState::Validating
                    )
                })
                .map(|j| PathBuf::from(&j.plan.output_path))
                .collect()
        };

        let temp_job_id = uuid::Uuid::new_v4().to_string();
        let job_tmp_dir = self.cache_jobs_dir.join(&temp_job_id);

        let cur_settings = self.get_app_settings();
        let effective_settings = app_settings.unwrap_or(&cur_settings);

        // Leftovers of an export that was cut off would block the output name.
        let out_dir = settings
            .output_dir
            .as_deref()
            .filter(|d| !d.trim().is_empty())
            .unwrap_or(&effective_settings.output_dir);
        remove_stale_parts(Path::new(out_dir), &reserved_paths);

        let plan_ctx = PlanCtx {
            reserved_paths: &reserved_paths,
            preview_hash,
            temp_jobs_dir: Some(&job_tmp_dir),
            app_settings: Some(effective_settings),
        };

        let tools = match tools_override {
            Some(t) => t.clone(),
            None => match self.get_tools() {
                Some(t) => t,
                None => {
                    let (cur_ffmpeg, cur_ffprobe) = self.get_tool_paths();
                    ToolsStatus {
                        ffmpeg: Some(crate::types::ToolInfo {
                            path: cur_ffmpeg.to_string_lossy().to_string(),
                            version: "7.0".into(),
                            is_master_build: false,
                            configuration: String::new(),
                        }),
                        ffprobe: Some(crate::types::ToolInfo {
                            path: cur_ffprobe.to_string_lossy().to_string(),
                            version: "7.0".into(),
                            is_master_build: false,
                            configuration: String::new(),
                        }),
                        encoders: Vec::new(),
                        filters: Vec::new(),
                        ok: true,
                        problem: None,
                    }
                }
            },
        };

        let built = build_plan(file, profile, &settings, &tools, &plan_ctx)?;

        if built.summary.needs_preview {
            return Err(AppError::new(
                ErrorCode::PreviewOutdated,
                "Preview first — enhancement must be checked on real frames.",
                None,
            ));
        }

        let job = Job {
            id: temp_job_id.clone(),
            file_id: file.id.clone(),
            source_path: file.path.clone(),
            source_stem: file.name.clone(),
            thumb_path: file.thumb_path.clone(),
            profile_id: settings.profile_id.clone(),
            profile_name: profile.name.clone(),
            settings,
            plan: built.summary.clone(),
            state: JobState::Queued,
            progress: None,
            speed: None,
            eta_s: None,
            stage_line: "Waiting".into(),
            created_at: chrono_rfc3339_now(),
            finished_at: None,
            report: None,
            error: None,
        };

        {
            let mut plans_guard = self.plans.lock().await;
            plans_guard.insert(job.id.clone(), built);
        }

        {
            let mut guard = self.jobs.write().await;
            guard.insert(job.id.clone(), job.clone());
        }

        (self.emit)(&job);
        let _ = self.tx.send(job.id.clone()).await;

        Ok(job)
    }

    pub async fn cancel_job(&self, id: &str) -> Result<(), AppError> {
        let cancel_token = {
            let mut cancels_guard = self.cancels.lock().await;
            cancels_guard.remove(id)
        };

        if let Some(token) = cancel_token {
            token.cancel();
            return Ok(());
        }

        // If it was still Queued, transition directly and drop stored plan
        let mut guard = self.jobs.write().await;
        if let Some(job) = guard.get_mut(id) {
            if job.state == JobState::Queued {
                transition(job, JobState::Cancelled)?;
                job.stage_line = "Cancelled".into();
                job.finished_at = Some(chrono_rfc3339_now());
                (self.emit)(job);
                drop(guard);
                self.plans.lock().await.remove(id);
            }
        }

        Ok(())
    }

    pub async fn remove_job(&self, id: &str) -> Result<(), AppError> {
        let mut guard = self.jobs.write().await;
        if let Some(job) = guard.get(id) {
            if matches!(
                job.state,
                JobState::Queued
                    | JobState::Done
                    | JobState::DoneWithWarnings
                    | JobState::Failed
                    | JobState::Cancelled
            ) {
                guard.shift_remove(id);
                drop(guard);
                self.plans.lock().await.remove(id);
                return Ok(());
            }
        }
        Err(AppError::new(
            ErrorCode::Internal,
            "Cannot remove a currently running export.",
            Some(id.to_string()),
        ))
    }

    pub async fn clear_finished(&self) -> Result<(), AppError> {
        let active_ids: HashSet<String> = {
            let mut guard = self.jobs.write().await;
            guard.retain(|_, j| {
                matches!(
                    j.state,
                    JobState::Queued
                        | JobState::Preparing
                        | JobState::Encoding
                        | JobState::Validating
                )
            });
            guard.keys().cloned().collect()
        };
        let mut plans_guard = self.plans.lock().await;
        plans_guard.retain(|id, _| active_ids.contains(id));
        Ok(())
    }

    pub async fn list_jobs(&self) -> Vec<Job> {
        let guard = self.jobs.read().await;
        guard.values().cloned().collect()
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_job(
        job_id: String,
        jobs: Arc<RwLock<IndexMap<String, Job>>>,
        plans: Arc<Mutex<HashMap<String, BuiltPlan>>>,
        cancels: Arc<Mutex<HashMap<String, CancellationToken>>>,
        ffmpeg: PathBuf,
        ffprobe: PathBuf,
        app_settings: AppSettings,
        cache_dir: PathBuf,
        emit: JobEmitter,
    ) {
        let cancel_token = CancellationToken::new();
        {
            let mut c_guard = cancels.lock().await;
            c_guard.insert(job_id.clone(), cancel_token.clone());
        }

        Self::run_job_inner(
            &job_id,
            &jobs,
            &plans,
            cancel_token,
            &ffmpeg,
            &ffprobe,
            &app_settings,
            &cache_dir,
            &emit,
        )
        .await;

        cancels.lock().await.remove(&job_id);
        plans.lock().await.remove(&job_id);
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_job_inner(
        job_id: &str,
        jobs: &Arc<RwLock<IndexMap<String, Job>>>,
        plans: &Arc<Mutex<HashMap<String, BuiltPlan>>>,
        cancel_token: CancellationToken,
        ffmpeg: &Path,
        ffprobe: &Path,
        app_settings: &AppSettings,
        cache_dir: &Path,
        emit: &JobEmitter,
    ) {
        // 1. Preparing
        let job_copy = {
            let mut guard = jobs.write().await;
            let job = match guard.get_mut(job_id) {
                Some(j) => j,
                None => return,
            };

            if job.state == JobState::Cancelled {
                return;
            }

            if let Err(e) = transition(job, JobState::Preparing) {
                tracing::error!("Job transition error: {e}");
                return;
            }
            job.stage_line = "Preparing".into();
            emit(job);

            job.clone()
        };

        let built = match plans.lock().await.remove(job_id) {
            Some(b) => b,
            None => {
                Self::fail_job(
                    job_id,
                    jobs,
                    AppError::new(
                        ErrorCode::Internal,
                        "Stored export plan not found for job.",
                        Some(job_id.to_string()),
                    ),
                    emit,
                )
                .await;
                return;
            }
        };

        let temp_job_dir = cache_dir.join(job_id);
        let _ = std::fs::create_dir_all(&temp_job_dir);

        let final_output = PathBuf::from(&built.summary.output_path);
        let part_output = final_output.with_extension("mp4.ffpart");
        // The output folder may be new or may have been deleted since it was chosen.
        // If it can't be made, FFmpeg reports why.
        if let Some(dir) = final_output.parent() {
            let _ = std::fs::create_dir_all(dir);
        }

        let tools = ToolsStatus {
            ffmpeg: Some(crate::types::ToolInfo {
                path: ffmpeg.to_string_lossy().to_string(),
                version: "7.0".into(),
                is_master_build: false,
                configuration: String::new(),
            }),
            ffprobe: Some(crate::types::ToolInfo {
                path: ffprobe.to_string_lossy().to_string(),
                version: "7.0".into(),
                is_master_build: false,
                configuration: String::new(),
            }),
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        // Inspect source media for validation (also verifies source still exists)
        let source_media =
            match crate::inspect::probe(&tools, Path::new(&job_copy.source_path)).await {
                Ok(m) => m,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&temp_job_dir);
                    Self::fail_job(job_id, jobs, e, emit).await;
                    return;
                }
            };

        // 2. Encoding state
        {
            let mut guard = jobs.write().await;
            if let Some(j) = guard.get_mut(job_id) {
                if let Err(e) = transition(j, JobState::Encoding) {
                    tracing::error!("{e}");
                }
                let codec_label = match j.settings.video_codec {
                    crate::types::VideoCodecChoice::H264 => "H.264",
                    crate::types::VideoCodecChoice::Hevc => "HEVC",
                    crate::types::VideoCodecChoice::Av1 => "AV1",
                };
                j.stage_line = format!("Encoding · {}", codec_label);
                emit(j);
            }
        }

        let start_time = Instant::now();
        let duration = source_media.duration_s.unwrap_or(10.0);
        let mut passes = &built.passes;
        let mut fell_back_to_cpu = false;

        let mut last_emit = Instant::now();
        let mut ema_speed: Option<f32> = None;

        'attempt: loop {
            let total_passes = passes.len();
            for (pass_idx, pass_args) in passes.iter().enumerate() {
                let pass_num = pass_idx + 1;
                let jobs_tick = jobs.clone();
                let job_id_tick = job_id.to_string();
                let emit_tick = emit.clone();

                let res = run_streaming(
                    ffmpeg,
                    pass_args,
                    cancel_token.clone(),
                    |tick: ProgressTick| {
                        let now = Instant::now();
                        if now.duration_since(last_emit).as_millis() < 250 && !tick.ended {
                            return;
                        }
                        last_emit = now;

                        let raw_p = if duration > 0.0 {
                            (tick.out_time_s / duration).clamp(0.0, 0.999) as f32
                        } else {
                            0.5
                        };

                        let p = if total_passes > 1 {
                            if pass_num == 1 {
                                raw_p * 0.5
                            } else {
                                0.5 + raw_p * 0.5
                            }
                        } else {
                            raw_p
                        };

                        if let Some(s) = tick.speed {
                            ema_speed = Some(match ema_speed {
                                Some(prev) => 0.3 * s + 0.7 * prev,
                                None => s,
                            });
                        }

                        let elapsed = start_time.elapsed().as_secs();
                        let eta_s = if elapsed >= 3 && ema_speed.unwrap_or(0.0) > 0.05 {
                            let remaining_s = (duration - tick.out_time_s).max(0.0);
                            Some((remaining_s / ema_speed.unwrap() as f64).round() as u32)
                        } else {
                            None
                        };

                        let jobs_inner = jobs_tick.clone();
                        let id_inner = job_id_tick.clone();
                        let emit_inner = emit_tick.clone();

                        // Update job asynchronously without blocking tick thread
                        tokio::spawn(async move {
                            let mut guard = jobs_inner.write().await;
                            if let Some(j) = guard.get_mut(&id_inner) {
                                j.progress = Some(p);
                                j.speed = ema_speed;
                                j.eta_s = eta_s;
                                emit_inner(j);
                            }
                        });
                    },
                )
                .await;

                match res {
                    Ok(()) => {}
                    Err(RunError::Cancelled) => {
                        let _ = std::fs::remove_file(&part_output);
                        let _ = std::fs::remove_dir_all(&temp_job_dir);
                        let mut guard = jobs.write().await;
                        if let Some(j) = guard.get_mut(job_id) {
                            let _ = transition(j, JobState::Cancelled);
                            j.stage_line = "Cancelled".into();
                            j.finished_at = Some(chrono_rfc3339_now());
                            emit(j);
                        }
                        return;
                    }
                    Err(RunError::Failed { app_error, .. }) => {
                        let _ = std::fs::remove_file(&part_output);
                        // A GPU encoder that fails gets one retry on the CPU.
                        let drive_problem = matches!(
                            app_error.code,
                            ErrorCode::DiskFull | ErrorCode::PermissionDenied
                        );
                        if let Some(cpu) = built.cpu_fallback.as_ref() {
                            if !fell_back_to_cpu && !drive_problem {
                                tracing::warn!("GPU encoder failed, retrying on CPU: {app_error}");
                                passes = cpu;
                                fell_back_to_cpu = true;
                                if let Some(j) = jobs.write().await.get_mut(job_id) {
                                    j.stage_line = "Encoding · CPU fallback".into();
                                    emit(j);
                                }
                                continue 'attempt;
                            }
                        }
                        let _ = std::fs::remove_dir_all(&temp_job_dir);
                        Self::fail_job(job_id, jobs, app_error, emit).await;
                        return;
                    }
                }
            }
            break;
        }

        // 3. Validating
        {
            let mut guard = jobs.write().await;
            if let Some(j) = guard.get_mut(job_id) {
                let _ = transition(j, JobState::Validating);
                j.stage_line = "Checking output".into();
                j.progress = Some(1.0);
                emit(j);
            }
        }

        let raw_encoder = built
            .passes
            .last()
            .and_then(|pass| {
                pass.windows(2)
                    .find(|w| w[0] == "-c:v")
                    .map(|w| w[1].clone())
            })
            .unwrap_or_else(|| "libx264".into());
        let encoder_str = match raw_encoder.as_str() {
            "copy" => "Stream copy",
            "libx264" => "CPU (libx264)",
            "libx265" => "CPU (libx265)",
            "libsvtav1" => "CPU (libsvtav1)",
            other => other,
        };

        let val_res = validate_output(
            &tools,
            &part_output,
            &built.expected,
            &source_media,
            encoder_str,
            fell_back_to_cpu,
            vec![],
        )
        .await;

        // Cancel pressed while the output was being checked: keep nothing.
        if cancel_token.is_cancelled() {
            let _ = std::fs::remove_file(&part_output);
            let _ = std::fs::remove_dir_all(&temp_job_dir);
            let mut guard = jobs.write().await;
            if let Some(j) = guard.get_mut(job_id) {
                let _ = transition(j, JobState::Cancelled);
                j.stage_line = "Cancelled".into();
                j.finished_at = Some(chrono_rfc3339_now());
                emit(j);
            }
            return;
        }

        match val_res {
            Ok(mut report) => {
                // Only overwrite an existing file when replace_existing is enabled (E6)
                if final_output.exists() {
                    if app_settings.replace_existing {
                        let _ = std::fs::remove_file(&final_output);
                    } else {
                        let _ = std::fs::remove_file(&part_output);
                        let _ = std::fs::remove_dir_all(&temp_job_dir);
                        Self::fail_job(
                            job_id,
                            jobs,
                            AppError::new(
                                ErrorCode::OutputCollision,
                                format!(
                                    "Output file already exists and Replace existing is off: {}",
                                    final_output.display()
                                ),
                                None,
                            ),
                            emit,
                        )
                        .await;
                        return;
                    }
                }
                if let Err(e) = std::fs::rename(&part_output, &final_output) {
                    let _ = std::fs::remove_file(&part_output);
                    let _ = std::fs::remove_dir_all(&temp_job_dir);
                    Self::fail_job(job_id, jobs, AppError::from(e), emit).await;
                    return;
                }
                report.output_path = final_output.to_string_lossy().to_string();

                let has_warnings = report
                    .validation
                    .iter()
                    .any(|c| c.result == ValidationResult::Warn);
                let target_state = if has_warnings {
                    JobState::DoneWithWarnings
                } else {
                    JobState::Done
                };

                let _ = std::fs::remove_dir_all(&temp_job_dir);

                let mut guard = jobs.write().await;
                if let Some(j) = guard.get_mut(job_id) {
                    let _ = transition(j, target_state);
                    j.finished_at = Some(chrono_rfc3339_now());
                    j.stage_line = if target_state == JobState::Done {
                        "Verified".into()
                    } else {
                        "Verified with notes".into()
                    };
                    j.report = Some(report);
                    emit(j);
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part_output);
                let _ = std::fs::remove_dir_all(&temp_job_dir);
                Self::fail_job(job_id, jobs, e, emit).await;
            }
        }
    }

    async fn fail_job(
        job_id: &str,
        jobs: &Arc<RwLock<IndexMap<String, Job>>>,
        err: AppError,
        emit: &JobEmitter,
    ) {
        let mut guard = jobs.write().await;
        if let Some(j) = guard.get_mut(job_id) {
            let _ = transition(j, JobState::Failed);
            j.finished_at = Some(chrono_rfc3339_now());
            j.stage_line = err.message.clone();
            j.error = Some(err);
            emit(j);
        }
    }
}

pub fn transition(job: &mut Job, to: JobState) -> Result<(), AppError> {
    let from = job.state;
    let legal = match (from, to) {
        (JobState::Queued, JobState::Preparing) => true,
        (JobState::Queued, JobState::Cancelled) => true,
        (JobState::Preparing, JobState::Encoding) => true,
        (JobState::Preparing, JobState::Failed) => true,
        (JobState::Preparing, JobState::Cancelled) => true,
        (JobState::Encoding, JobState::Validating) => true,
        (JobState::Encoding, JobState::Preparing) => true, // HW fallback
        (JobState::Encoding, JobState::Failed) => true,
        (JobState::Encoding, JobState::Cancelled) => true,
        (JobState::Validating, JobState::Cancelled) => true,
        (JobState::Validating, JobState::Done) => true,
        (JobState::Validating, JobState::DoneWithWarnings) => true,
        (JobState::Validating, JobState::Failed) => true,
        _ => false,
    };

    if !legal {
        return Err(AppError::new(
            ErrorCode::Internal,
            format!("Illegal job state transition from {from:?} to {to:?}"),
            Some(job.id.clone()),
        ));
    }

    job.state = to;
    Ok(())
}

/// Deletes `*.mp4.ffpart` files that no export here owns. One still being written
/// by another process is locked on Windows, so deleting it just fails.
fn remove_stale_parts(out_dir: &Path, reserved: &HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(out_dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let is_part = path.to_string_lossy().ends_with(".mp4.ffpart");
        if is_part && !reserved.contains(&path.with_extension("")) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn chrono_rfc3339_now() -> String {
    // Formats current UTC timestamp in ISO 8601 / RFC 3339
    let now = std::time::SystemTime::now();
    let dt: chrono::DateTime<chrono::Utc> = now.into();
    dt.to_rfc3339()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        Action, Canvas, EncoderChoice, ExportSettings, Fit, QualityMode, VideoCodecChoice,
    };

    fn make_dummy_job() -> Job {
        let s = ExportSettings {
            profile_id: "youtube".into(),
            action: Action::Optimize,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: crate::types::AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        };
        let p = crate::types::PlanSummary {
            mode: crate::types::PlanMode::Remux,
            bullets: vec![],
            output_path: "out.mp4".into(),
            output_name: "out.mp4".into(),
            target_width: 1920,
            target_height: 1080,
            estimate: None,
            needs_preview: false,
            settings_hash: "hash".into(),
            warnings: vec![],
            nothing_to_change: false,
            replaces_existing: None,
            upscale: None,
        };
        Job {
            id: "j1".into(),
            file_id: "f1".into(),
            source_path: "src.mp4".into(),
            source_stem: "src".into(),
            thumb_path: None,
            profile_id: "youtube".into(),
            profile_name: "YouTube".into(),
            settings: s,
            plan: p,
            state: JobState::Queued,
            progress: None,
            speed: None,
            eta_s: None,
            stage_line: "Waiting".into(),
            created_at: "2026-11-23T00:00:00Z".into(),
            finished_at: None,
            report: None,
            error: None,
        }
    }

    #[test]
    fn stale_parts_are_removed_but_active_ones_stay() {
        let dir = std::env::temp_dir().join(format!("ff_parts_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["old.mp4.ffpart", "busy.mp4.ffpart", "done.mp4"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        remove_stale_parts(&dir, &HashSet::from([dir.join("busy.mp4")]));
        assert!(!dir.join("old.mp4.ffpart").exists());
        assert!(dir.join("busy.mp4.ffpart").exists());
        assert!(dir.join("done.mp4").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a16_transitions() {
        let mut j = make_dummy_job();
        assert!(transition(&mut j, JobState::Preparing).is_ok());
        assert!(transition(&mut j, JobState::Encoding).is_ok());
        assert!(transition(&mut j, JobState::Validating).is_ok());
        assert!(transition(&mut j, JobState::Done).is_ok());

        // Illegal: Done -> Encoding
        assert!(transition(&mut j, JobState::Encoding).is_err());
    }

    #[test]
    fn jobs_use_discovered_tool_paths() {
        let emit_dummy = Arc::new(|_j: &Job| {});
        let jm = JobManager::new(
            2,
            PathBuf::from("initial/ffmpeg.exe"),
            PathBuf::from("initial/ffprobe.exe"),
            std::env::temp_dir().join("ff_test_cache_jobs"),
            emit_dummy,
        );
        let (p1, p2) = jm.get_tool_paths();
        assert_eq!(p1, PathBuf::from("initial/ffmpeg.exe"));
        assert_eq!(p2, PathBuf::from("initial/ffprobe.exe"));

        jm.set_tool_paths(
            PathBuf::from("discovered/ffmpeg.exe"),
            PathBuf::from("discovered/ffprobe.exe"),
        );
        let (p1, p2) = jm.get_tool_paths();
        assert_eq!(p1, PathBuf::from("discovered/ffmpeg.exe"));
        assert_eq!(p2, PathBuf::from("discovered/ffprobe.exe"));
    }
}
