//! 加密备份与恢复（.csmanbak）。

use std::fs;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use serde_json::{Map, Value, json};
use sha2::Sha256;

use crate::infra::i18n::{t, tf};
use crate::model;
use crate::infra::secrets;

const FORMAT: &str = "csman-backup";
const FORMAT_VERSION: i64 = 1;
const KDF_ITERATIONS: u32 = 600_000;
pub const MIN_PASSWORD: usize = 8;
const BACKUP_FILES: [&str; 4] = [
    "projects.yaml",
    "connections.yaml",
    "editors.yaml",
    "config.yaml",
];
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct BackupInfo {
    pub created_at: String,
    pub csman_version: String,
    pub hint: String,
}

pub struct BackupResult {
    pub path: PathBuf,
    pub files: Vec<String>,
    pub project_passwords: usize,
    pub connection_passwords: usize,
}

pub struct RestoreResult {
    pub files: Vec<String>,
    pub backup_dir: String,
    pub passwords: usize,
}

// ---------- 时间 ----------

#[cfg(windows)]
fn now_parts() -> (u16, u16, u16, u16, u16, u16) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut stamp = unsafe { std::mem::zeroed::<SYSTEMTIME>() };
    unsafe { GetLocalTime(&mut stamp) };
    (
        stamp.wYear,
        stamp.wMonth,
        stamp.wDay,
        stamp.wHour,
        stamp.wMinute,
        stamp.wSecond,
    )
}

#[cfg(not(windows))]
fn now_parts() -> (u16, u16, u16, u16, u16, u16) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        y as u16,
        m as u16,
        d as u16,
        (rest / 3600) as u16,
        ((rest % 3600) / 60) as u16,
        (rest % 60) as u16,
    )
}

fn stamp() -> String {
    let (y, m, d, h, mi, s) = now_parts();
    format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}")
}

fn iso_now() -> String {
    let (y, m, d, h, mi, s) = now_parts();
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}")
}

pub fn default_name() -> String {
    format!("csman-backup-{}.csmanbak", stamp())
}

// ---------- 加密 ----------

fn derive(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, KDF_ITERATIONS, &mut key);
    key
}

fn create_cipher(password: &str, salt: &[u8]) -> Result<Aes256Gcm, String> {
    Aes256Gcm::new_from_slice(&derive(password, salt))
        .map_err(|_| t("backup.password_process_failed").to_string())
}

// ---------- 收集 / 还原 ----------

fn collect_files() -> Result<Map<String, Value>, String> {
    let dir = model::config_dir();
    let mut files = Map::new();
    for name in BACKUP_FILES {
        let path = dir.join(name);
        if path.is_file() {
            let text = fs::read_to_string(&path).map_err(|e| {
                tf(
                    "backup.read_failed",
                    &[
                        ("path", &path.display().to_string()),
                        ("error", &e.to_string()),
                    ],
                )
            })?;
            files.insert(name.to_string(), Value::String(text));
        }
    }
    if files.is_empty() {
        return Err(tf(
            "backup.no_config_files",
            &[("path", &dir.display().to_string())],
        ));
    }
    Ok(files)
}

fn collect_passwords() -> Result<Value, String> {
    let (projects, connections, _, _) = model::load_all()?;
    let mut out_projects = Map::new();
    for project in &projects {
        let service = secrets::service(&project.name);
        let mut found = Map::new();
        for secret in &project.secrets {
            if let Some(value) = secrets::get(&service, &secret.key).filter(|v| !v.is_empty()) {
                found.insert(secret.key.clone(), Value::String(value));
            }
        }
        for database in &project.databases {
            let key = secrets::db_key(&database.name);
            if let Some(value) = secrets::get(&service, &key).filter(|v| !v.is_empty()) {
                found.insert(key, Value::String(value));
            }
        }
        if !found.is_empty() {
            out_projects.insert(project.name.clone(), Value::Object(found));
        }
    }

    let mut out_connections = Map::new();
    let service = secrets::global_service();
    for connection in &connections {
        if let Some(value) = secrets::get(&service, &connection.name).filter(|v| !v.is_empty()) {
            out_connections.insert(connection.name.clone(), Value::String(value));
        }
    }

    Ok(json!({
        "projects": out_projects,
        "connections": out_connections,
    }))
}

fn restore_passwords(data: &Value) -> usize {
    let mut count = 0;
    if let Some(projects) = data.get("projects").and_then(Value::as_object) {
        for (project, items) in projects {
            let Some(items) = items.as_object() else {
                continue;
            };
            let service = secrets::service(project);
            for (key, value) in items {
                if let Some(value) = value.as_str().filter(|v| !v.is_empty())
                    && secrets::set(&service, key, value).is_ok() {
                        count += 1;
                    }
            }
        }
    }
    if let Some(connections) = data.get("connections").and_then(Value::as_object) {
        let service = secrets::global_service();
        for (name, value) in connections {
            if let Some(value) = value.as_str().filter(|v| !v.is_empty())
                && secrets::set(&service, name, value).is_ok() {
                    count += 1;
                }
        }
    }
    count
}

// ---------- 对外接口 ----------

pub fn read_info(src: &Path) -> Result<BackupInfo, String> {
    let wrapper = load_wrapper(src)?;
    Ok(BackupInfo {
        created_at: wrapper
            .get("created_at")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        csman_version: wrapper
            .get("csman_version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        hint: wrapper
            .get("hint")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

pub fn create_backup(dest: &Path, password: &str, hint: &str) -> Result<BackupResult, String> {
    if password.chars().count() < MIN_PASSWORD {
        let min = MIN_PASSWORD.to_string();
        return Err(tf("backup.password_too_short", &[("min", &min)]));
    }
    // 与 GUI / CLI 的 YAML 写入共用文件锁，避免备份到写了一半的配置。
    let _lock = model::lock_writes()?;
    let created_at = iso_now();
    let payload = json!({
        "created_at": created_at,
        "csman_version": APP_VERSION,
        "files": collect_files()?,
        "passwords": collect_passwords()?,
    });

    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce);
    let cipher = create_cipher(password, &salt)?;
    let plain = serde_json::to_vec(&payload).map_err(|e| {
        tf(
            "backup.prepare_failed",
            &[("error", &e.to_string())],
        )
    })?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| t("backup.encrypt_failed").to_string())?;

    let wrapper = json!({
        "format": FORMAT,
        "version": FORMAT_VERSION,
        "created_at": created_at,
        "csman_version": APP_VERSION,
        "hint": hint.trim(),
        "kdf": {
            "algorithm": "pbkdf2-sha256",
            "iterations": KDF_ITERATIONS,
            "salt": B64.encode(salt),
        },
        "cipher": "aes-256-gcm",
        "nonce": B64.encode(nonce),
        "payload": B64.encode(encrypted),
    });
    let text = serde_json::to_string_pretty(&wrapper).map_err(|e| {
        tf(
            "backup.generate_failed",
            &[("error", &e.to_string())],
        )
    })?;
    atomic_write(dest, &text)?;

    let passwords = payload.get("passwords").cloned().unwrap_or(Value::Null);
    let projects = passwords
        .get("projects")
        .and_then(Value::as_object)
        .map(|map| map.values().filter_map(Value::as_object).map(Map::len).sum())
        .unwrap_or(0);
    let connections = passwords
        .get("connections")
        .and_then(Value::as_object)
        .map(Map::len)
        .unwrap_or(0);
    let mut files: Vec<String> = payload
        .get("files")
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    files.sort();

    Ok(BackupResult {
        path: dest.to_path_buf(),
        files,
        project_passwords: projects,
        connection_passwords: connections,
    })
}

pub fn restore_backup(src: &Path, password: &str) -> Result<RestoreResult, String> {
    let wrapper = load_wrapper(src)?;
    let salt = wrapper
        .get("kdf")
        .and_then(|kdf| kdf.get("salt"))
        .and_then(Value::as_str)
        .and_then(|text| B64.decode(text).ok())
        .ok_or(t("backup.bad_password"))?;
    let nonce = wrapper
        .get("nonce")
        .and_then(Value::as_str)
        .and_then(|text| B64.decode(text).ok())
        .ok_or(t("backup.bad_password"))?;
    let blob = wrapper
        .get("payload")
        .and_then(Value::as_str)
        .and_then(|text| B64.decode(text).ok())
        .ok_or(t("backup.bad_password"))?;
    let cipher = create_cipher(password, &salt)?;
    let plain = cipher
        .decrypt(Nonce::from_slice(&nonce), blob.as_slice())
        .map_err(|_| t("backup.bad_password").to_string())?;
    let payload: Value = serde_json::from_slice(&plain)
        .map_err(|_| t("backup.bad_password").to_string())?;

    let mut files = Map::new();
    if let Some(items) = payload.get("files").and_then(Value::as_object) {
        for (name, text) in items {
            if BACKUP_FILES.contains(&name.as_str())
                && let Some(text) = text.as_str()
            {
                files.insert(name.clone(), Value::String(text.to_string()));
            }
        }
    }
    if files.is_empty() {
        return Err(t("backup.no_files_in_backup").into());
    }

    // 覆盖留底、写回配置与恢复凭据全程持锁，避免与并发写入交错。
    let _lock = model::lock_writes()?;
    let dir = model::config_dir();
    let stamp = stamp();
    let existing: Vec<&String> = files
        .keys()
        .filter(|name| dir.join(name.as_str()).exists())
        .collect();
    let mut backup_dir = String::new();
    if !existing.is_empty() {
        let target = dir.join(format!("restore-bak-{stamp}"));
        fs::create_dir_all(&target).map_err(|e| {
            tf(
                "backup.create_dir_failed",
                &[
                    ("path", &target.display().to_string()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
        for name in &existing {
            let from = dir.join(name.as_str());
            let to = target.join(name.as_str());
            fs::copy(&from, &to).map_err(|e| {
                tf(
                    "backup.copy_failed",
                    &[
                        ("path", &from.display().to_string()),
                        ("error", &e.to_string()),
                    ],
                )
            })?;
        }
        backup_dir = target.display().to_string();
    }

    for (name, text) in &files {
        if let Some(text) = text.as_str() {
            atomic_write(&dir.join(name), text)?;
        }
    }

    let passwords = payload
        .get("passwords")
        .map(restore_passwords)
        .unwrap_or(0);
    let mut names: Vec<String> = files.keys().cloned().collect();
    names.sort();

    Ok(RestoreResult {
        files: names,
        backup_dir,
        passwords,
    })
}

fn load_wrapper(src: &Path) -> Result<Value, String> {
    if !src.is_file() {
        return Err(tf(
            "backup.file_not_found",
            &[("path", &src.display().to_string())],
        ));
    }
    let text = fs::read_to_string(src)
        .map_err(|_| t("backup.invalid_file").to_string())?;
    let wrapper: Value =
        serde_json::from_str(&text).map_err(|_| t("backup.invalid_file").to_string())?;
    if wrapper.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(t("backup.not_backup_file").into());
    }
    let version = wrapper.get("version").and_then(Value::as_i64).unwrap_or(0);
    if version > FORMAT_VERSION {
        return Err(t("backup.version_too_new").into());
    }
    if !wrapper.get("payload").map(Value::is_string).unwrap_or(false) {
        return Err(t("backup.missing_payload").into());
    }
    Ok(wrapper)
}

fn atomic_write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| {
            tf(
                "backup.create_dir_failed",
                &[
                    ("path", &dir.display().to_string()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, text).map_err(|e| {
        tf(
            "backup.write_failed",
            &[
                ("path", &tmp.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })?;
    if path.exists() {
        fs::remove_file(path).map_err(|e| {
            tf(
                "backup.overwrite_failed",
                &[
                    ("path", &path.display().to_string()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        tf(
            "backup.write_failed",
            &[
                ("path", &path.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })
}
