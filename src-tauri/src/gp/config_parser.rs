//! Metadata only. Never open a portal configuration, authentication cookie,
//! private key, HIP payload or other GlobalProtect file for reading.
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

#[derive(Debug, Serialize)]
pub struct ConfigFileInfo {
    pub name: String,
    pub path: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub last_modified: Option<String>,
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for root in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "LOCALAPPDATA",
    ] {
        let Some(base) = std::env::var_os(root).map(PathBuf::from) else {
            continue;
        };
        if !base.is_absolute()
            || !matches!(base.components().next(),
            Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        {
            continue;
        }
        let gp = base.join(r"Palo Alto Networks\GlobalProtect");
        if root == "ProgramData" {
            dirs.push(gp.join(r"shared\config"));
        }
        if root == "LOCALAPPDATA" {
            dirs.push(base.join(r"PaloAltoNetworks\GlobalProtect"));
        }
        dirs.push(gp);
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

// https://knowledgebase.paloaltonetworks.com/KCSArticleDetail?id=kA10g000000PNPR
fn config_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "pangps.xml" | "pan-gp-config.xml" | "pangpha.xml" | "pangp.xml" | "pansetup.ini"
    ) || lower
        .strip_prefix("panportalcfg_")
        .and_then(|stem| stem.strip_suffix(".dat"))
        .is_some_and(|id| !id.is_empty())
}

fn inventory(dir: &Path, files: &mut Vec<ConfigFileInfo>) -> io::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for (index, item) in entries.enumerate() {
        if index >= 4096 {
            return Err(io::Error::other(
                "Configuration directory exceeds 4,096 entries",
            ));
        }
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        if !config_name(&name) || !item.file_type()?.is_file() {
            continue;
        }
        if files.len() >= 256 {
            return Err(io::Error::other(
                "Configuration inventory exceeds 256 files",
            ));
        }
        let metadata = item.metadata()?;
        files.push(ConfigFileInfo {
            name,
            path: item.path().to_string_lossy().into_owned(),
            exists: true,
            size_bytes: metadata.len(),
            last_modified: metadata
                .modified()
                .ok()
                .map(|t| DateTime::<Utc>::from(t).to_rfc3339()),
        });
    }
    Ok(())
}

pub fn list_config_files() -> Result<Vec<ConfigFileInfo>, String> {
    let mut files = Vec::new();
    for dir in candidate_dirs() {
        inventory(&dir, &mut files)
            .map_err(|e| format!("Cannot inventory {} ({e}).", dir.display()))?;
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_allowlist_excludes_all_authentication_caches() {
        for name in [
            "PanPortalCfg_example.dat",
            "panPORTALcfg_12.DAT",
            "PanGPS.xml",
            "PanSetup.ini",
        ] {
            assert!(config_name(name));
        }
        for name in [
            "PanPUAC_test.dat",
            "PanPPAC_test.dat",
            "HIP_example.dat",
            "PanPortalCfg_x.dat.old",
            "PanPortalCfg_.dat",
            "test.xml",
        ] {
            assert!(!config_name(name));
        }
    }

    #[test]
    fn inventory_serializes_metadata_only() {
        let dir = std::env::temp_dir().join(format!("gp-medic-{}", uuid::Uuid::new_v4()));
        let path = dir.join("PanPortalCfg_test.dat");
        fs::create_dir(&dir).unwrap();
        fs::write(&path, b"test-content").unwrap();
        let mut files = Vec::new();
        let result = inventory(&dir, &mut files);
        fs::remove_file(path).unwrap();
        fs::remove_dir(&dir).unwrap();
        result.unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].size_bytes, 12);
        let json = serde_json::to_string(&files).unwrap();
        assert!(!json.contains("test-content"));
        assert!(inventory(&dir, &mut files).is_ok());
    }
}
