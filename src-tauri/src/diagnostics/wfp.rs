use super::probe;
use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WfpFilter {
    pub filter_id: String,
    pub filter_name: String,
    pub provider: String,
    pub layer: String,
    pub action: String,
    pub weight: String,
    pub conditions: Vec<String>,
    pub is_gp_filter: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WfpAnalysisResult {
    pub total_filters: usize,
    pub gp_filters: Vec<WfpFilter>,
    pub blocking_filters: Vec<WfpFilter>,
    pub warnings: Vec<String>,
    pub timestamp: String,
}

pub async fn analyze_wfp_filters() -> Result<WfpAnalysisResult, String> {
    // Parse the XML netsh actually exports. Do not leave machine policy data
    // in filters.xml in the working directory.
    let path = std::env::temp_dir().join(format!("gp-medic-{}.xml", uuid::Uuid::new_v4()));
    let file = path.to_string_lossy();
    let result = async {
        probe::run(
            "netsh.exe",
            &["wfp", "show", "filters", &format!("file={file}")],
            &[],
            15,
        )
        .await?;
        let mut data: WfpAnalysisResult =
            probe::powershell(include_str!("wfp.ps1"), &[("GP_WFP", &file)], 25).await?;
        data.timestamp = Utc::now().to_rfc3339();
        Ok(data)
    }
    .await;
    let _ = tokio::fs::remove_file(&path).await;
    result
}
