//! 首次启动时把旧包名 `com.coolapk.desktop` 下的用户数据搬到 `com.coolapk.windows`。
//!
//! 包身份换掉之后，Tauri 的 `app_data_dir()` 也跟着从 `%APPDATA%\com.coolapk.desktop`
//! 变成 `%APPDATA%\com.coolapk.windows`。如果不做处理，从桌面版升级上来的用户会看到
//! 「登录没了、设置回到默认、收藏夹空了」——数据其实还在磁盘上，只是没人去读。
//!
//! 迁移规则刻意保守，只在**首次启动**执行一次（写完标记文件就不再进）：
//! - 新目录缺失的文件直接复制，已有的文件不覆盖；
//! - `settings.json` 逐键合并，旧值优先，新版本独有的键保留默认值；
//! - 只搬用户数据，不搬图片缓存与日志（那些重新生成即可）。

use std::path::{Path, PathBuf};

/// 旧版本的包标识，对应 `%APPDATA%\com.coolapk.desktop`。
const LEGACY_IDENTIFIER: &str = "com.coolapk.desktop";
/// 当前的包标识，对应 `%APPDATA%\com.coolapk.windows`。
const CURRENT_IDENTIFIER: &str = "com.coolapk.windows";
/// 迁移完成标记，存在即不再重复迁移。
const MARKER_FILE: &str = ".migrated-from-desktop";

/// 新目录里没有就直接复制的文件。顺序按重要性排，日志里可读。
const COPY_FILES: &[&str] = &[
    "accounts.json",
    "startup_state.json",
    "search_history.json",
    "recent_emojis.json",
    "favorite_content_index.json",
    "publish_drafts.json",
    "comment_drafts.json",
    "message_drafts.json",
    "publish_topics.json",
    "session_cookie.txt",
];

/// 启动时调用：把旧包名的数据迁移到当前包名目录。
///
/// 返回值是给人看的迁移摘要（没有可迁移内容时返回 `None`）。之所以返回而不是直接写
/// 日志：这一步必须在日志插件初始化之前完成，否则插件读到的仍是空目录，所以只能由
/// 调用方在日志系统就绪后补记。
pub fn migrate_legacy_app_data() -> Option<String> {
    let new_dir = current_data_dir()?;
    let old_dir = old_data_dir(&new_dir)?;
    match migrate_dirs(&old_dir, &new_dir) {
        Ok(MigrationReport { copied, merged_settings }) if copied.is_empty() && !merged_settings => {
            // 没有旧数据，或之前已经迁移过：保持安静，不刷日志。
            None
        }
        Ok(report) => Some(format!(
            "已从 {} 迁移用户数据：复制 {} 个文件（{}），设置合并{}",
            old_dir.display(),
            report.copied.len(),
            if report.copied.is_empty() {
                "无".to_string()
            } else {
                report.copied.join("、")
            },
            if report.merged_settings { "完成" } else { "跳过" }
        )),
        Err(error) => Some(format!("迁移旧版用户数据失败：{error}")),
    }
}

/// `%APPDATA%\com.coolapk.windows`；取不到环境变量时返回 `None`（不迁移）。
fn current_data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join(CURRENT_IDENTIFIER))
}

/// 旧目录与当前目录同级，只换最后一段名称。
fn old_data_dir(current: &Path) -> Option<PathBuf> {
    let parent = current.parent()?;
    Some(parent.join(LEGACY_IDENTIFIER))
}

#[derive(Debug, Default)]
struct MigrationReport {
    copied: Vec<String>,
    merged_settings: bool,
}

/// 执行一次迁移。`new_dir` 不存在时会创建。
fn migrate_dirs(old_dir: &Path, new_dir: &Path) -> Result<MigrationReport, String> {
    let mut report = MigrationReport::default();
    if !old_dir.is_dir() {
        return Ok(report);
    }
    std::fs::create_dir_all(new_dir).map_err(|error| error.to_string())?;
    if new_dir.join(MARKER_FILE).exists() {
        return Ok(report);
    }

    for name in COPY_FILES {
        let source = old_dir.join(name);
        let target = new_dir.join(name);
        if !source.is_file() || target.exists() {
            continue;
        }
        if std::fs::copy(&source, &target).is_ok() {
            report.copied.push((*name).to_string());
        }
    }

    let legacy_settings = old_dir.join("settings.json");
    let current_settings = new_dir.join("settings.json");
    if legacy_settings.is_file() {
        report.merged_settings = merge_settings(&legacy_settings, &current_settings)?;
    }

    let marker = format!(
        "source={}\nmigrated_at={}\n",
        old_dir.display(),
        chrono::Utc::now().to_rfc3339()
    );
    std::fs::write(new_dir.join(MARKER_FILE), marker).map_err(|error| error.to_string())?;
    Ok(report)
}

/// 把旧 `settings.json` 的键合并进新文件：旧值优先，新版本独有的键保持不变。
fn merge_settings(legacy: &Path, current: &Path) -> Result<bool, String> {
    let old_raw = std::fs::read_to_string(legacy).map_err(|error| error.to_string())?;
    let Ok(serde_json::Value::Object(old)) = serde_json::from_str::<serde_json::Value>(&old_raw)
    else {
        return Ok(false);
    };

    let mut merged = std::fs::read_to_string(current)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|value| match value {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    for (key, value) in old {
        merged.insert(key, value);
    }

    let raw = serde_json::to_string_pretty(&serde_json::Value::Object(merged))
        .map_err(|error| error.to_string())?;
    std::fs::write(current, raw).map_err(|error| error.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "coolapk-migrate-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_missing_files_without_overwriting() {
        let root = temp_dir("copy");
        let old = root.join("com.coolapk.desktop");
        let new = root.join("com.coolapk.windows");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("accounts.json"), "{\"accounts\":[1]}").unwrap();
        std::fs::write(old.join("search_history.json"), "[\"旧搜索\"]").unwrap();
        // 新目录里已经存在的文件不能被旧文件覆盖。
        std::fs::write(new.join("search_history.json"), "[]").unwrap();

        let report = migrate_dirs(&old, &new).unwrap();

        assert_eq!(report.copied, vec!["accounts.json".to_string()]);
        assert_eq!(
            std::fs::read_to_string(new.join("search_history.json")).unwrap(),
            "[]"
        );
        assert!(new.join(MARKER_FILE).exists());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn merges_settings_with_legacy_values_winning() {
        let root = temp_dir("merge");
        let old = root.join("com.coolapk.desktop");
        let new = root.join("com.coolapk.windows");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(
            old.join("settings.json"),
            "{\"theme\":\"dark\",\"sidebarCollapsed\":true}",
        )
        .unwrap();
        std::fs::write(
            new.join("settings.json"),
            "{\"theme\":\"light\",\"density\":\"compact\"}",
        )
        .unwrap();

        let report = migrate_dirs(&old, &new).unwrap();

        assert!(report.merged_settings);
        let merged: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(new.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(merged["theme"], "dark");
        assert_eq!(merged["sidebarCollapsed"], true);
        // 新版本独有的键要保留，不能被旧文件抹掉。
        assert_eq!(merged["density"], "compact");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn second_run_is_a_noop() {
        let root = temp_dir("idempotent");
        let old = root.join("com.coolapk.desktop");
        let new = root.join("com.coolapk.windows");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("accounts.json"), "{}").unwrap();
        migrate_dirs(&old, &new).unwrap();
        std::fs::remove_file(new.join("accounts.json")).unwrap();

        let report = migrate_dirs(&old, &new).unwrap();

        assert!(report.copied.is_empty());
        assert!(!report.merged_settings);
        assert!(!new.join("accounts.json").exists());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_legacy_directory_does_nothing() {
        let root = temp_dir("absent");
        let old = root.join("com.coolapk.desktop");
        let new = root.join("com.coolapk.windows");
        std::fs::create_dir_all(&root).unwrap();

        let report = migrate_dirs(&old, &new).unwrap();

        assert!(report.copied.is_empty());
        assert!(!new.join(MARKER_FILE).exists());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn old_dir_sits_next_to_current_dir() {
        let current = PathBuf::from(r"C:\Users\someone\AppData\Roaming\com.coolapk.windows");
        assert_eq!(
            old_data_dir(&current).unwrap(),
            PathBuf::from(r"C:\Users\someone\AppData\Roaming\com.coolapk.desktop")
        );
    }
}
