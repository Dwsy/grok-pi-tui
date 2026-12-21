//! Persistent model-catalog cache for external Pi sessions.
//!
//! Pi's startup handshake (`SessionCreated`) can take several seconds to fetch
//! the live model list. This module hydrates `AppView.models` immediately at
//! startup so `/model`, `Ctrl+M`, `NextModel`, and `CycleThinkingLevel` work
//! before Pi finishes booting:
//!
//! 1. Warm launch: read `${GROK_HOME:-~/.grok-pi}/pi-models-cache.json`.
//! 2. Cold launch (no cache yet): synthesize an initial catalog from Pi's
//!    already-existing local files (`~/.pi/agent/models.json` and
//!    `~/.pi/agent/settings.json`).
//! 3. Live refresh: every time Pi returns `new_models` on `SessionCreated`,
//!    `WorktreeSessionCreated`, or `SessionLoaded`, overwrite the cache
//!    atomically in the background with the latest authoritative catalog.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use agent_client_protocol as acp;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::pi_model_config::PiModelConfigSnapshot;
use crate::pi_resource_config::resolve_pi_agent_dir;
use xai_grok_shell::sampling::types::ReasoningEffort;

const CACHE_VERSION: u32 = 1;
const CACHE_FILENAME: &str = "pi-models-cache.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct PiModelSourceMtimes {
    #[serde(default)]
    models_json_mtime_ms: Option<u64>,
    #[serde(default)]
    settings_json_mtime_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CacheSyncKey {
    digest: String,
    source_mtimes: PiModelSourceMtimes,
}

/// In-process BLAKE3 digest + source mtime snapshot of the last model catalog
/// known to be on disk, avoiding redundant disk writes on every startup.
static LAST_SYNCED_KEY: OnceLock<Mutex<Option<CacheSyncKey>>> = OnceLock::new();

fn last_synced_key() -> &'static Mutex<Option<CacheSyncKey>> {
    LAST_SYNCED_KEY.get_or_init(|| Mutex::new(None))
}

fn record_synced_key(key: CacheSyncKey) {
    if let Ok(mut guard) = last_synced_key().lock() {
        *guard = Some(key);
    }
}

fn matches_synced_key(key: &CacheSyncKey) -> bool {
    last_synced_key()
        .lock()
        .ok()
        .is_some_and(|guard| guard.as_ref() == Some(key))
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let dur = modified.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(dur.as_millis()).ok()
}

fn current_source_mtimes() -> PiModelSourceMtimes {
    let Ok(agent_dir) = resolve_pi_agent_dir() else {
        return PiModelSourceMtimes::default();
    };
    PiModelSourceMtimes {
        models_json_mtime_ms: file_mtime_ms(&agent_dir.join("models.json")),
        settings_json_mtime_ms: file_mtime_ms(&agent_dir.join("settings.json")),
    }
}

fn compute_models_digest(models: &acp::SessionModelState) -> anyhow::Result<String> {
    let bytes = serde_json::to_vec(models)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PiModelsCacheFile {
    version: u32,
    #[serde(default)]
    digest: String,
    #[serde(default)]
    source_mtimes: PiModelSourceMtimes,
    models: acp::SessionModelState,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PiSettingsModelHints {
    #[serde(default)]
    default_provider: Option<String>,
    #[serde(default)]
    default_model: Option<String>,
    #[serde(default)]
    default_thinking_level: Option<String>,
    #[serde(default)]
    enabled_models: Vec<String>,
}

/// Resolve `${GROK_HOME:-~/.grok-pi}/pi-models-cache.json`.
pub fn pi_models_cache_path() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("GROK_HOME") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join(CACHE_FILENAME));
        }
    }
    Some(xai_dirs::home_dir()?.join(".grok-pi").join(CACHE_FILENAME))
}

/// Load the best available initial model catalog before Pi finishes starting:
/// cache first (when `~/.pi/agent/{models,settings}.json` mtimes have not changed),
/// falling back to Pi's existing `~/.pi/agent/{models,settings}.json`.
pub fn load_initial_pi_models() -> Option<acp::SessionModelState> {
    let source_mtimes = current_source_mtimes();
    if let Some(path) = pi_models_cache_path()
        && let Some(cached) = load_cache_from_path(&path, &source_mtimes)
    {
        return Some(cached);
    }
    load_cold_start_models_from_pi_config()
}

fn load_cache_from_path(
    path: &Path,
    expected_mtimes: &PiModelSourceMtimes,
) -> Option<acp::SessionModelState> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed: PiModelsCacheFile = serde_json::from_str(&raw).ok()?;
    if parsed.version != CACHE_VERSION || parsed.models.available_models.is_empty() {
        return None;
    }
    // If Pi's `models.json` or `settings.json` mtime changed since the cache was
    // written, invalidate the cache so startup immediately reflects the edits.
    if parsed.source_mtimes != *expected_mtimes {
        return None;
    }
    let digest = if !parsed.digest.is_empty() {
        parsed.digest
    } else {
        compute_models_digest(&parsed.models).ok()?
    };
    record_synced_key(CacheSyncKey {
        digest,
        source_mtimes: parsed.source_mtimes,
    });
    Some(parsed.models)
}

/// Persist the latest authoritative Pi model catalog atomically off the UI thread,
/// skipping disk writes whenever both the BLAKE3 digest and Pi source-file mtimes
/// match what is already cached.
pub fn save_pi_models_async(models: acp::SessionModelState) {
    if models.available_models.is_empty() {
        return;
    }
    let Ok(digest) = compute_models_digest(&models) else {
        return;
    };
    let source_mtimes = current_source_mtimes();
    let sync_key = CacheSyncKey {
        digest,
        source_mtimes,
    };
    if matches_synced_key(&sync_key) {
        return;
    }
    let Some(path) = pi_models_cache_path() else {
        return;
    };
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(move || {
            if let Err(err) = save_cache_to_path(&path, &models, &sync_key) {
                tracing::debug!(%err, path = %path.display(), "failed to write Pi model cache");
            }
        });
    } else if let Err(err) = save_cache_to_path(&path, &models, &sync_key) {
        tracing::debug!(%err, path = %path.display(), "failed to write Pi model cache");
    }
}

fn read_existing_cache_key(path: &Path) -> Option<CacheSyncKey> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed: PiModelsCacheFile = serde_json::from_str(&raw).ok()?;
    if parsed.version != CACHE_VERSION {
        return None;
    }
    let digest = if !parsed.digest.is_empty() {
        parsed.digest
    } else {
        compute_models_digest(&parsed.models).ok()?
    };
    Some(CacheSyncKey {
        digest,
        source_mtimes: parsed.source_mtimes,
    })
}

fn save_cache_to_path(
    path: &Path,
    models: &acp::SessionModelState,
    sync_key: &CacheSyncKey,
) -> anyhow::Result<()> {
    if read_existing_cache_key(path).as_ref() == Some(sync_key) {
        record_synced_key(sync_key.clone());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = PiModelsCacheFile {
        version: CACHE_VERSION,
        digest: sync_key.digest.clone(),
        source_mtimes: sync_key.source_mtimes.clone(),
        models: models.clone(),
    };
    let bytes = serde_json::to_vec(&payload)?;
    let tmp_path = path.with_extension(format!("json.tmp-{}", std::process::id()));
    let mut file = fs::File::create(&tmp_path)?;
    file.write_all(&bytes)?;
    file.flush()?;
    drop(file);
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    record_synced_key(sync_key.clone());
    Ok(())
}

fn model_key(provider: &str, model_id: &str) -> String {
    let provider = provider.trim();
    let model_id = model_id.trim();
    if provider.is_empty() {
        model_id.to_string()
    } else {
        format!("{provider}::{model_id}")
    }
}

fn model_display_label(name: &str, provider: &str) -> String {
    let label = name.trim();
    let provider = provider.trim();
    if provider.is_empty() || label.is_empty() {
        return label.to_string();
    }
    if label.ends_with(&format!("· {provider}")) || label.starts_with(&format!("{provider}/")) {
        return label.to_string();
    }
    format!("{label} · {provider}")
}

fn acp_effort_for_pi_level(level: &str) -> Option<&'static str> {
    match level.trim().to_ascii_lowercase().as_str() {
        "off" | "none" => Some("none"),
        "minimal" => Some("minimal"),
        "low" => Some("low"),
        "medium" => Some("medium"),
        "high" => Some("high"),
        "xhigh" | "max" => Some("max"),
        _ => None,
    }
}

/// Canonical Pi thinking-level string for a pager reasoning effort.
/// Pi stores canonical levels (`off`/`minimal`/…/`xhigh`/`max`) in
/// `defaultThinkingLevel` and translates per model at session start, so this
/// mapping is lossless (unlike the ACP wire collapse in
/// [`acp_effort_for_pi_level`]).
pub fn pi_level_for_reasoning_effort(effort: ReasoningEffort) -> &'static str {
    match effort {
        ReasoningEffort::None => "off",
        ReasoningEffort::Minimal => "minimal",
        ReasoningEffort::Low => "low",
        ReasoningEffort::Medium => "medium",
        ReasoningEffort::High => "high",
        ReasoningEffort::Xhigh => "xhigh",
        ReasoningEffort::Max => "max",
    }
}

/// Canonical pager effort for a Pi thinking-level string.
pub fn reasoning_effort_for_pi_level(level: &str) -> Option<ReasoningEffort> {
    match level.trim().to_ascii_lowercase().as_str() {
        "off" | "none" => Some(ReasoningEffort::None),
        "minimal" => Some(ReasoningEffort::Minimal),
        "low" => Some(ReasoningEffort::Low),
        "medium" => Some(ReasoningEffort::Medium),
        "high" => Some(ReasoningEffort::High),
        "xhigh" => Some(ReasoningEffort::Xhigh),
        "max" => Some(ReasoningEffort::Max),
        _ => None,
    }
}

/// Resolve Pi's `settings.json` path.
pub fn pi_settings_path() -> Option<PathBuf> {
    resolve_pi_agent_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}

/// Pi persisted defaults (`defaultProvider`/`defaultModel` as a catalog key,
/// `defaultThinkingLevel` as a canonical effort) read from `settings.json`.
/// Both come back `None` when Pi has no such settings. The ACP wire carries
/// only the session's current model/effort, so selector `· default` badges
/// read defaults from here.
pub fn load_pi_default_hints() -> (Option<acp::ModelId>, Option<ReasoningEffort>) {
    let Some(path) = pi_settings_path() else {
        return (None, None);
    };
    load_pi_default_hints_at(&path)
}

fn load_pi_default_hints_at(path: &Path) -> (Option<acp::ModelId>, Option<ReasoningEffort>) {
    let settings: PiSettingsModelHints = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    // Pi only resolves a default model when provider *and* model are both set.
    let default_model = match (
        settings.default_provider.as_deref().map(str::trim),
        settings.default_model.as_deref().map(str::trim),
    ) {
        (Some(provider), Some(model_id)) if !provider.is_empty() && !model_id.is_empty() => {
            Some(acp::ModelId::new(model_key(provider, model_id)))
        }
        _ => None,
    };
    let default_thinking_level = settings
        .default_thinking_level
        .as_deref()
        .and_then(reasoning_effort_for_pi_level);
    (default_model, default_thinking_level)
}

/// Persist the selected model as Pi's startup default
/// (`defaultProvider` + `defaultModel` in `settings.json`), mirroring Pi's
/// `SettingsManager.setDefaultModelAndProvider`. Returns the `provider/model`
/// display form for the confirmation toast. Only the two default keys are
/// touched; every other setting is preserved verbatim.
pub fn persist_pi_default_model(
    model_id: &acp::ModelId,
    info: Option<&acp::ModelInfo>,
) -> anyhow::Result<String> {
    let path =
        pi_settings_path().ok_or_else(|| anyhow::anyhow!("could not resolve Pi agent dir"))?;
    let (provider, bare_id) = split_pi_model_id(model_id, info);
    persist_pi_default_model_at(&path, provider, bare_id)
}

fn persist_pi_default_model_at(
    path: &Path,
    provider: Option<&str>,
    model_id: &str,
) -> anyhow::Result<String> {
    let provider = provider
        .map(str::trim)
        .filter(|provider| !provider.is_empty())
        .ok_or_else(|| anyhow::anyhow!("could not resolve provider for Pi model {model_id}"))?;
    let model_id = model_id.trim();
    if model_id.is_empty() {
        return Err(anyhow::anyhow!("Pi model id must not be empty"));
    }
    update_pi_settings_at(path, |doc| {
        doc.insert("defaultProvider".into(), json!(provider));
        doc.insert("defaultModel".into(), json!(model_id));
    })?;
    Ok(format!("{provider}/{model_id}"))
}

/// Persist the selected thinking level as Pi's startup default
/// (`defaultThinkingLevel` in `settings.json`), mirroring Pi's
/// `SettingsManager.setDefaultThinkingLevel`. Returns the Pi level string.
pub fn persist_pi_default_thinking_level(effort: ReasoningEffort) -> anyhow::Result<&'static str> {
    let path =
        pi_settings_path().ok_or_else(|| anyhow::anyhow!("could not resolve Pi agent dir"))?;
    let level = pi_level_for_reasoning_effort(effort);
    persist_pi_default_thinking_level_at(&path, level)?;
    Ok(level)
}

fn persist_pi_default_thinking_level_at(path: &Path, level: &str) -> anyhow::Result<()> {
    update_pi_settings_at(path, |doc| {
        doc.insert("defaultThinkingLevel".into(), json!(level));
    })
}

fn split_pi_model_id<'a>(
    id: &'a acp::ModelId,
    info: Option<&'a acp::ModelInfo>,
) -> (Option<&'a str>, &'a str) {
    let raw = id.0.as_ref();
    if let Some((provider, model_id)) = raw.split_once("::") {
        return (Some(provider), model_id);
    }
    let meta = info.and_then(|info| info.meta.as_ref());
    let provider = meta
        .and_then(|meta| meta.get("provider"))
        .and_then(Value::as_str);
    let model_id = meta
        .and_then(|meta| meta.get("modelId"))
        .and_then(Value::as_str)
        .unwrap_or(raw);
    (provider, model_id)
}

/// Read-modify-write Pi `settings.json` touching only the keys `mutate` sets.
/// Fails fast on invalid/non-object JSON instead of clobbering the file.
fn update_pi_settings_at(
    path: &Path,
    mutate: impl FnOnce(&mut Map<String, Value>),
) -> anyhow::Result<()> {
    let mut doc: Map<String, Value> = match fs::read_to_string(path) {
        Ok(raw) => {
            let parsed: Value = serde_json::from_str(&raw).map_err(|err| {
                anyhow::anyhow!(
                    "Pi settings.json is not valid JSON ({}): {err}",
                    path.display()
                )
            })?;
            match parsed {
                Value::Object(map) => map,
                _ => {
                    return Err(anyhow::anyhow!(
                        "Pi settings.json must be a JSON object: {}",
                        path.display()
                    ));
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(err) => {
            return Err(anyhow::anyhow!(
                "failed to read Pi settings.json ({}): {err}",
                path.display()
            ));
        }
    };
    mutate(&mut doc);
    let mut bytes = serde_json::to_vec_pretty(&Value::Object(doc))?;
    bytes.push(b'\n');
    write_pi_settings_atomic(path, &bytes)
}

fn write_pi_settings_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension(format!("json.tmp-{}", std::process::id()));
    let write_result = (|| -> anyhow::Result<()> {
        let mut file = fs::File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        drop(file);
        fs::rename(&tmp_path, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_result
}

fn default_reasoning_efforts() -> Vec<Value> {
    [
        ("none", "Off"),
        ("minimal", "Minimal"),
        ("low", "Low"),
        ("medium", "Medium"),
        ("high", "High"),
        ("max", "Max"),
    ]
    .into_iter()
    .map(|(value, label)| json!({ "id": value, "value": value, "label": label }))
    .collect()
}

fn parse_enabled_model_spec(spec: &str) -> Option<(String, String)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Strip optional trailing `:effort` (e.g., `anthropic/claude-sonnet-4:high`).
    let without_effort = if let Some((head, tail)) = trimmed.rsplit_once(':') {
        if !head.is_empty() && acp_effort_for_pi_level(tail).is_some() {
            head
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    if let Some((provider, model_id)) = without_effort.split_once("::") {
        let p = provider.trim();
        let m = model_id.trim();
        if !p.is_empty() && !m.is_empty() {
            return Some((p.to_string(), m.to_string()));
        }
    }
    if let Some((provider, model_id)) = without_effort.split_once('/') {
        let p = provider.trim();
        let m = model_id.trim();
        if !p.is_empty() && !m.is_empty() {
            return Some((p.to_string(), m.to_string()));
        }
    }
    None
}

fn build_fallback_model_info(
    provider: &str,
    model_id: &str,
    display_name: &str,
    thinking_level: Option<&str>,
) -> (acp::ModelId, acp::ModelInfo) {
    let key = model_key(provider, model_id);
    let id = acp::ModelId::new(key);
    let mut meta = Map::new();
    if !provider.is_empty() {
        meta.insert("provider".into(), json!(provider));
    }
    meta.insert("modelId".into(), json!(model_id));
    meta.insert("acceptsImages".into(), json!(true));
    if let Some(level) = thinking_level
        && let Some(effort) = acp_effort_for_pi_level(level)
    {
        meta.insert("supportsReasoningEffort".into(), json!(true));
        meta.insert("reasoningEffort".into(), json!(effort));
        meta.insert(
            "reasoningEfforts".into(),
            Value::Array(default_reasoning_efforts()),
        );
    }
    let label = model_display_label(display_name, provider);
    let info = acp::ModelInfo::new(id.clone(), label).meta(Some(meta));
    (id, info)
}

fn load_cold_start_models_from_pi_config() -> Option<acp::SessionModelState> {
    let agent_dir = resolve_pi_agent_dir().ok()?;
    let settings: PiSettingsModelHints = fs::read_to_string(agent_dir.join("settings.json"))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let thinking_level = settings.default_thinking_level.as_deref();

    let mut available: IndexMap<acp::ModelId, acp::ModelInfo> = IndexMap::new();

    if let Ok(snapshot) = PiModelConfigSnapshot::load_from_path(agent_dir.join("models.json")) {
        for (provider, provider_cfg) in &snapshot.document.providers {
            for model in &provider_cfg.models {
                if model.id.trim().is_empty() {
                    continue;
                }
                let key = model_key(provider, &model.id);
                let id = acp::ModelId::new(key);
                let mut meta = Map::new();
                if !provider.is_empty() {
                    meta.insert("provider".into(), json!(provider));
                }
                meta.insert("modelId".into(), json!(model.id));
                if let Some(tokens) = model.context_window {
                    meta.insert("totalContextTokens".into(), json!(tokens));
                }
                if let Some(tokens) = model.max_tokens {
                    meta.insert("maxTokens".into(), json!(tokens));
                }
                if let Some(api) = model.api.as_ref().or(provider_cfg.api.as_ref()) {
                    meta.insert("api".into(), json!(api));
                }
                if let Some(base_url) = provider_cfg.base_url.as_ref() {
                    meta.insert("baseUrl".into(), json!(base_url));
                }
                let accepts_images = if model.input.is_empty() {
                    true
                } else {
                    model
                        .input
                        .iter()
                        .any(|modality| modality.eq_ignore_ascii_case("image"))
                };
                meta.insert("acceptsImages".into(), json!(accepts_images));
                let reasoning = model.reasoning.unwrap_or(false);
                meta.insert("reasoning".into(), json!(reasoning));
                if !model.input.is_empty() {
                    meta.insert(
                        "inputModalities".into(),
                        Value::Array(model.input.iter().cloned().map(Value::String).collect()),
                    );
                }
                if reasoning {
                    meta.insert("supportsReasoningEffort".into(), json!(true));
                    if let Some(level) = thinking_level
                        && let Some(effort) = acp_effort_for_pi_level(level)
                    {
                        meta.insert("reasoningEffort".into(), json!(effort));
                    }
                    meta.insert(
                        "reasoningEfforts".into(),
                        Value::Array(default_reasoning_efforts()),
                    );
                }
                let raw_name = if model.name.trim().is_empty() {
                    model.id.as_str()
                } else {
                    model.name.as_str()
                };
                let label = model_display_label(raw_name, provider);
                let info = acp::ModelInfo::new(id.clone(), label).meta(Some(meta));
                available.insert(id, info);
            }
        }
    }

    for spec in &settings.enabled_models {
        if let Some((provider, model_id)) = parse_enabled_model_spec(spec) {
            let key = acp::ModelId::new(model_key(&provider, &model_id));
            if !available.contains_key(&key) {
                let (id, info) =
                    build_fallback_model_info(&provider, &model_id, &model_id, thinking_level);
                available.insert(id, info);
            }
        }
    }

    let default_id = match (
        settings.default_provider.as_deref().map(str::trim),
        settings.default_model.as_deref().map(str::trim),
    ) {
        (Some(provider), Some(model_id)) if !provider.is_empty() && !model_id.is_empty() => {
            let key = acp::ModelId::new(model_key(provider, model_id));
            if !available.contains_key(&key) {
                let (id, info) =
                    build_fallback_model_info(provider, model_id, model_id, thinking_level);
                available.insert(id, info);
            }
            Some(key)
        }
        _ => None,
    };

    let current = default_id.or_else(|| available.keys().next().cloned())?;
    Some(acp::SessionModelState::new(
        current,
        available.into_values().collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn temp_settings_path(name: &str) -> (PathBuf, PathBuf) {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "pi-settings-test-{name}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("settings.json");
        (dir, path)
    }

    #[test]
    fn persist_default_model_preserves_unknown_keys() {
        let (dir, path) = temp_settings_path("model");
        fs::write(
            &path,
            r#"{"theme":"dark","customFuture":{"keep":"yes"},"defaultThinkingLevel":"high"}"#,
        )
        .expect("seed settings");

        let display =
            persist_pi_default_model_at(&path, Some("anthropic"), "claude-x").expect("persist");
        assert_eq!(display, "anthropic/claude-x");

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read back")).expect("parse");
        assert_eq!(doc["defaultProvider"], json!("anthropic"));
        assert_eq!(doc["defaultModel"], json!("claude-x"));
        assert_eq!(doc["theme"], json!("dark"));
        assert_eq!(doc["customFuture"]["keep"], json!("yes"));
        assert_eq!(doc["defaultThinkingLevel"], json!("high"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn persist_default_model_requires_provider() {
        let (dir, path) = temp_settings_path("noprovider");
        let err = persist_pi_default_model_at(&path, None, "claude-x").expect_err("must fail");
        assert!(err.to_string().contains("provider"), "err={err}");
        assert!(!path.exists(), "no file written on failure");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn persist_default_thinking_level_writes_canonical_pi_level() {
        let (dir, path) = temp_settings_path("thinking");
        fs::write(&path, r#"{"defaultModel":"m"}"#).expect("seed settings");

        persist_pi_default_thinking_level_at(
            &path,
            pi_level_for_reasoning_effort(ReasoningEffort::None),
        )
        .expect("persist");
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read back")).expect("parse");
        assert_eq!(doc["defaultThinkingLevel"], json!("off"));
        assert_eq!(doc["defaultModel"], json!("m"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn persist_fails_fast_on_invalid_json() {
        let (dir, path) = temp_settings_path("invalid");
        fs::write(&path, "not json").expect("seed settings");
        let err = persist_pi_default_thinking_level_at(&path, "high").expect_err("must fail");
        assert!(err.to_string().contains("not valid JSON"), "err={err}");
        assert_eq!(fs::read_to_string(&path).expect("read back"), "not json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hints_round_trip_persisted_defaults() {
        let (dir, path) = temp_settings_path("hints");
        persist_pi_default_model_at(&path, Some("openai"), "gpt-x").expect("persist model");
        persist_pi_default_thinking_level_at(&path, "xhigh").expect("persist thinking");

        let (model, thinking) = load_pi_default_hints_at(&path);
        assert_eq!(
            model.map(|id| id.0.to_string()),
            Some("openai::gpt-x".to_string())
        );
        assert_eq!(thinking, Some(ReasoningEffort::Xhigh));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pi_level_mapping_is_lossless_at_canonical_level() {
        for effort in [
            ReasoningEffort::None,
            ReasoningEffort::Minimal,
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Xhigh,
            ReasoningEffort::Max,
        ] {
            assert_eq!(
                reasoning_effort_for_pi_level(pi_level_for_reasoning_effort(effort)),
                Some(effort)
            );
        }
        assert_eq!(reasoning_effort_for_pi_level("bogus"), None);
    }
}
