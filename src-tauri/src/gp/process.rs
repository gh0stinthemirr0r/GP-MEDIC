use std::mem::size_of;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::ERROR_NO_MORE_FILES;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

#[derive(Debug, Clone, Default)]
pub struct GpProcessStatus {
    pub agent_running: bool,
    pub agent_pid: Option<u32>,
    pub service_running: bool,
    pub service_pid: Option<u32>,
    pub hip_running: bool,
    pub hip_pid: Option<u32>,
    pub scan_failed: bool,
}

impl GpProcessStatus {
    fn observe(&mut self, name: &str, pid: u32) {
        // PanGPSupport.exe and PanGpHipMp.exe are distinct helper programs.
        if name.eq_ignore_ascii_case("PanGPA.exe") {
            self.agent_running = true;
            self.agent_pid = Some(pid);
        } else if name.eq_ignore_ascii_case("PanGPS.exe") {
            self.service_running = true;
            self.service_pid = Some(pid);
        } else if name.eq_ignore_ascii_case("PanGPHip.exe") {
            self.hip_running = true;
            self.hip_pid = Some(pid);
        }
    }
}

/// Only read image names and PIDs. No process handles, memory or command lines.
fn snapshot() -> windows::core::Result<GpProcessStatus> {
    let mut status = GpProcessStatus::default();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: The snapshot is owned here and closed on all paths. ToolHelp writes
    // a PROCESSENTRY32W into the initialized, correctly sized stack allocation.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let _owner = OwnedHandle::from_raw_handle(snapshot.0 as _);
        Process32FirstW(snapshot, &mut entry)?;
        loop {
            // Ignore non-GP names before allocating a string.
            let name = &entry.szExeFile;
            if name[0] == u16::from(b'P') || name[0] == u16::from(b'p') {
                let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                status.observe(&String::from_utf16_lossy(&name[..len]), entry.th32ProcessID);
            }
            if let Err(e) = Process32NextW(snapshot, &mut entry) {
                if e.code() != ERROR_NO_MORE_FILES.to_hresult() {
                    return Err(e);
                }
                break;
            }
        }
    }
    Ok(status)
}

pub fn detect_gp_processes() -> GpProcessStatus {
    snapshot().unwrap_or_else(|error| {
        tracing::warn!(%error, "Unable to read Windows process snapshot");
        GpProcessStatus {
            scan_failed: true,
            ..Default::default()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_do_not_impersonate_service() {
        let mut status = GpProcessStatus::default();
        status.observe("PanGPSupport.exe", 1);
        status.observe("PanGPHipMp.exe", 2);
        status.observe("NotPanGPA.exe", 3);
        assert!(!status.service_running && !status.agent_running && !status.hip_running);
        status.observe("PANGPS.EXE", 4);
        status.observe("PanGpHip.exe", 5);
        assert_eq!(status.service_pid, Some(4));
        assert_eq!(status.hip_pid, Some(5));
    }

    #[test]
    fn process_snapshot_reaches_the_end_of_the_list() {
        assert!(snapshot().is_ok());
    }
}
