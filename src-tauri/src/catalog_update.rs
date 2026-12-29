use super::{home_dir, write_atomic, BUNDLED_MODEL_CATALOG};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, sync::Mutex};

const MANIFEST: &str = include_str!("../model-data/manifest.json");
const URL: &str =
    "https://raw.githubusercontent.com/Muggle-akko/swidex/main/src-tauri/model-data/manifest.json";
const CACHE: &str = ".swidex/public-models.json";
static UPDATE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u64,
    commit: String,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    manifest: Manifest,
    raw: String,
    updated: String,
}

#[derive(Serialize)]
pub(super) struct Status {
    version: u64,
    count: usize,
    updated: String,
    added: Vec<String>,
    warning: Option<String>,
}

fn fetch(url: &str, limit: &str) -> Result<Vec<u8>, String> {
    let output = super::platform::curl()
        .args([
            "-q",
            "-fsS",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--proto",
            "=https",
            "--max-filesize",
            limit,
            url,
        ])
        .env_remove("OPENAI_API_KEY")
        .env_remove("CODEX_API_KEY")
        .output()
        .map_err(|_| "无法启动更新请求")?;
    if !output.status.success() || output.stdout.len() > limit.parse().unwrap() {
        return Err("无法获取公开模型库，继续使用已有版本。".into());
    }
    Ok(output.stdout)
}

fn verified(snapshot: &Snapshot) -> Result<Value, String> {
    let bad = "模型库校验失败，已保留原版本。";
    if format!("{:x}", Sha256::digest(snapshot.raw.as_bytes())) != snapshot.manifest.sha256 {
        return Err(bad.into());
    }
    let data: Value = serde_json::from_str(&snapshot.raw).map_err(|_| bad)?;
    let mut seen = std::collections::HashSet::new();
    let mut models = Vec::new();
    for m in data["models"].as_array().ok_or(bad)? {
        if m["visibility"] != "list" || m["supported_in_api"] != true {
            continue;
        }
        let id = m["slug"].as_str().ok_or(bad)?;
        if id.is_empty()
            || !seen.insert(id)
            || m["context_window"].as_u64().unwrap_or(0) == 0
            || !m["supported_reasoning_levels"].is_array()
            || !(m["model_messages"]["instructions_template"].is_string()
                || m["base_instructions"].is_string())
        {
            return Err(bad.into());
        }
        models.push(m);
    }
    if models.is_empty() {
        return Err(bad.into());
    }
    Ok(json!({"models":models}))
}

fn current(home: &Path) -> (Status, Value) {
    let base: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let cached = fs::read(home.join(CACHE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok())
        .filter(|s| s.manifest.version > base.version)
        .and_then(|s| Some((s.manifest.version, verified(&s).ok()?, s.updated)));
    let (version, data, updated) = cached.unwrap_or_else(|| {
        (
            base.version,
            serde_json::from_str(BUNDLED_MODEL_CATALOG).unwrap(),
            "内置".into(),
        )
    });
    (
        Status {
            version,
            count: data["models"].as_array().unwrap().len(),
            updated,
            added: vec![],
            warning: None,
        },
        data,
    )
}

pub(super) fn public_models(home: &Path) -> Value {
    current(home).1
}

fn refresh(
    home: &Path,
    get: impl Fn(&str, &str) -> Result<Vec<u8>, String>,
) -> Result<Status, String> {
    let (mut status, old) = current(home);
    let manifest: Manifest =
        serde_json::from_slice(&get(URL, "4096")?).map_err(|_| "模型库版本信息无效")?;
    if manifest.version <= status.version {
        return Ok(status);
    }
    if manifest.commit.len() != 40 || !manifest.commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("模型库来源无效".into());
    }
    let url = format!(
        "https://raw.githubusercontent.com/openai/codex/{}/codex-rs/models-manager/models.json",
        manifest.commit
    );
    let snapshot = Snapshot {
        manifest,
        raw: String::from_utf8(get(&url, "8388608")?).map_err(|_| "模型库编码无效")?,
        updated: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    };
    let data = verified(&snapshot)?;
    let models = data["models"].as_array().unwrap();
    status.added = models
        .iter()
        .filter(|m| {
            !old["models"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["slug"] == m["slug"])
        })
        .map(|m| m["slug"].as_str().unwrap().to_owned())
        .collect();
    fs::create_dir_all(home.join(".swidex")).map_err(|e| e.to_string())?;
    write_atomic(
        &home.join(CACHE),
        &serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?,
    )?;
    status.version = snapshot.manifest.version;
    status.updated = snapshot.updated;
    status.count = models.len();
    Ok(status)
}

#[tauri::command]
pub(super) async fn model_library(check: bool) -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home_dir()?;
        if !check {
            return Ok(current(&home).0);
        }
        let _guard = UPDATE.lock().map_err(|_| "模型库更新锁异常")?;
        Ok(refresh(&home, fetch).unwrap_or_else(|warning| {
            let mut status = current(&home).0;
            status.warning = Some(warning);
            status
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_are_verified_and_never_change_active_catalog() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let (base, mut data) = current(home);
        data["models"][0]["slug"] = json!("future-model");
        let raw = data.to_string();
        let version = base.version + 1;
        let manifest = |v: u64| {
            json!({"version":v,"commit":"a".repeat(40),"sha256":format!("{:x}",Sha256::digest(raw.as_bytes()))}).to_string().into_bytes()
        };
        let result = refresh(home, |url, _| {
            Ok(if url == URL {
                manifest(version)
            } else {
                raw.clone().into_bytes()
            })
        })
        .unwrap();
        assert_eq!(result.added, ["future-model"]);
        assert_eq!(current(home).0.version, version);
        assert!(refresh(home, |url, _| Ok(if url == URL {
            manifest(version + 1)
        } else {
            vec![]
        }))
        .is_err());
        assert_eq!(current(home).0.version, version);
        assert_eq!(
            refresh(home, |url, _| {
                assert_eq!(url, URL);
                Ok(manifest(version))
            })
            .unwrap()
            .version,
            version
        );
        assert!(!home.join(super::super::MODEL_CATALOG).exists());
        assert!(!home.join(".codex").exists());
        fs::write(home.join(CACHE), "broken").unwrap();
        assert_eq!(current(home).0.version, base.version);
    }
}
