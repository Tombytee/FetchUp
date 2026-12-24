//! Detects the real Windows version and native CPU, even under x64/x86 emulation.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    X64,
    X86,
    Arm64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub os: String,
    pub arch: Arch,
    pub build: u32,
}

#[cfg(windows)]
pub fn detect() -> SystemInfo {
    use windows_sys::Win32::System::SystemInformation::{IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};

    let (mut process, mut native) = (0u16, 0u16);
    // SAFETY: the pseudo handle is always valid and both out pointers are live locals.
    let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) } != 0;
    let arch = match native {
        IMAGE_FILE_MACHINE_ARM64 if ok => Arch::Arm64,
        IMAGE_FILE_MACHINE_AMD64 if ok => Arch::X64,
        _ if ok => Arch::X86,
        _ => Arch::X64,
    };
    let v = windows_version::OsVersion::current();
    let name = match (v.major, v.build) {
        (10, b) if b >= 22000 => "Windows 11",
        (10, _) => "Windows 10",
        _ => "Windows",
    };
    SystemInfo { os: format!("{name} (build {})", v.build), arch, build: v.build }
}

/// Lets `cargo test` run on non-Windows machines.
#[cfg(not(windows))]
pub fn detect() -> SystemInfo {
    SystemInfo { os: "Unsupported OS".into(), arch: Arch::X64, build: 0 }
}
