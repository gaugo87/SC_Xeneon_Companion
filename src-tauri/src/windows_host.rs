use crate::catalog::Channel;
use std::{
    fs,
    mem::{size_of, zeroed},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    Security::Credentials::*,
    System::{Diagnostics::ToolHelp::*, Threading::*},
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};
use zeroize::Zeroizing;

fn target(channel: Channel) -> Vec<u16> {
    format!("SC Flight Companion/Telemetry/{}\0", channel.name())
        .encode_utf16()
        .collect()
}
pub fn read(channel: Channel) -> Option<Zeroizing<String>> {
    read_name(&target(channel))
}
pub(crate) fn read_name(name: &[u16]) -> Option<Zeroizing<String>> {
    unsafe {
        let mut ptr = null_mut();
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return None;
        }
        let cred = &*ptr;
        let s = if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
            let b =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            std::str::from_utf8(b)
                .ok()
                .map(|t| Zeroizing::new(t.to_owned()))
        } else {
            None
        };
        CredFree(ptr.cast());
        s
    }
}
pub fn save(channel: Channel, phrase: Zeroizing<String>) -> Result<(), &'static str> {
    if phrase.is_empty()
        || phrase.len() > sc_telemetry_client::PASSPHRASE_MAX
        || phrase.bytes().any(|b| !(32..=126).contains(&b))
    {
        return Err("Enter a valid passphrase");
    }
    save_name(target(channel), phrase)
}
pub(crate) fn save_name(
    mut name: Vec<u16>,
    mut phrase: Zeroizing<String>,
) -> Result<(), &'static str> {
    unsafe {
        let mut cred: CREDENTIALW = zeroed();
        cred.Type = CRED_TYPE_GENERIC;
        cred.TargetName = name.as_mut_ptr();
        cred.CredentialBlobSize = phrase.len() as _;
        cred.CredentialBlob = phrase.as_mut_ptr();
        cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
        if CredWriteW(&cred, 0) == 0 {
            return Err("Windows could not save the passphrase");
        }
    }
    Ok(())
}
pub fn forget(channel: Channel) -> Result<(), &'static str> {
    if unsafe { CredDeleteW(target(channel).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
        && read(channel).is_some()
    {
        return Err("Windows could not remove this passphrase");
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub channel: Channel,
    pub root: std::path::PathBuf,
    pub hotfix: bool,
    pub build: Option<String>,
    pub pid: u32,
}
fn identify(path: &Path, pid: u32) -> Option<Game> {
    let bin = path.parent()?;
    if !path
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("StarCitizen.exe")
        || !bin.file_name()?.to_str()?.eq_ignore_ascii_case("bin64")
    {
        return None;
    }
    let root = bin.parent()?;
    let folder = root.file_name()?.to_str()?.to_ascii_uppercase();
    let channel = match folder.as_str() {
        "LIVE" | "HOTFIX" => Channel::Live,
        "PTU" => Channel::Ptu,
        _ => return None,
    };
    let manifest = fs::read(root.join("build_manifest.id")).ok().and_then(|b| {
        serde_json::from_slice::<serde_json::Value>(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b))
            .ok()
    });
    let hotfix = folder == "HOTFIX"
        || channel == Channel::Live
            && manifest
                .as_ref()
                .and_then(|v| v["Data"]["Branch"].as_str())
                .is_some_and(|s| s.to_ascii_lowercase().ends_with("-hotfix"));
    let build = manifest
        .as_ref()
        .and_then(|v| {
            let n = &v["Data"]["RequestedP4ChangeNum"];
            n.as_str()
                .map(String::from)
                .or_else(|| n.as_u64().map(|x| x.to_string()))
        })
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    Some(Game {
        channel,
        root: root.to_owned(),
        hotfix,
        build,
        pid,
    })
}

pub fn detect() -> Result<Option<Game>, &'static str> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err("Process list unavailable");
        }
        let mut p: PROCESSENTRY32W = zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut p);
        let mut ids = Vec::new();
        while ok != 0 {
            let end = p
                .szExeFile
                .iter()
                .position(|&x| x == 0)
                .unwrap_or(p.szExeFile.len());
            if String::from_utf16_lossy(&p.szExeFile[..end]).eq_ignore_ascii_case("StarCitizen.exe")
            {
                ids.push(p.th32ProcessID)
            }
            ok = Process32NextW(snap, &mut p);
        }
        let finished = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(snap);
        if !finished {
            return Err("Process list unavailable");
        }
        if ids.is_empty() {
            return Ok(None);
        }
        if ids.len() != 1 {
            return Err("Multiple games detected");
        }
        let pid = ids[0];
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return Err("Game path unavailable");
        }
        let mut buf = vec![0u16; 32768];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 {
            return Err("Game path unavailable");
        }
        identify(
            Path::new(&String::from_utf16_lossy(&buf[..n as usize])),
            pid,
        )
        .map(Some)
        .ok_or("Unknown game channel")
    }
}
pub fn foreground(pid: u32) -> bool {
    let mut current = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut current);
    }
    current == pid && pid != 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_channels() {
        for name in ["LIVE", "PTU"] {
            let p = format!("fixture/{name}/Bin64/StarCitizen.exe");
            assert_eq!(identify(Path::new(&p), 1).unwrap().channel.name(), name);
        }
        assert!(identify(Path::new("fixture/EPTU/Bin64/StarCitizen.exe"), 1).is_none());
        let hotfix = identify(Path::new("fixture/HOTFIX/Bin64/StarCitizen.exe"), 1).unwrap();
        assert!(hotfix.hotfix);
        assert_eq!(hotfix.channel, Channel::Live);
        assert_ne!(target(Channel::Live), target(Channel::Ptu));
    }
    #[test]
    fn hotfix_manifest_in_live_keeps_its_label() {
        let root = tempfile::tempdir().unwrap();
        for folder in ["LIVE", "PTU"] {
            let dir = root.path().join(folder);
            fs::create_dir(&dir).unwrap();
            fs::write(
                dir.join("build_manifest.id"),
                r#"{"Data":{"Branch":"sc-alpha-4.8.0-hotfix","RequestedP4ChangeNum":"123"}}"#,
            )
            .unwrap();
            let game = identify(&dir.join("Bin64/StarCitizen.exe"), 1).unwrap();
            assert_eq!(game.hotfix, folder == "LIVE");
            assert_eq!(game.build.as_deref(), Some("123"));
        }
    }
}
// Validate ownership of the local endpoint before providing any credential.
// A wildcard IPv6 listener can accept IPv4-mapped loopback connections.
pub fn owns_endpoint(pid: u32, port: u16) -> bool {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    for family in [AF_INET, AF_INET6] {
        let mut size = 0;
        unsafe {
            GetExtendedTcpTable(
                null_mut(),
                &mut size,
                0,
                family as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            );
        }
        if !(4..=16_777_216).contains(&size) {
            continue;
        }
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        if unsafe {
            GetExtendedTcpTable(
                data.as_mut_ptr().cast(),
                &mut size,
                0,
                family as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        } != 0
        {
            continue;
        }
        let n = data[0] as usize;
        let width = if family == AF_INET {
            size_of::<MIB_TCPROW_OWNER_PID>()
        } else {
            size_of::<MIB_TCP6ROW_OWNER_PID>()
        };
        if n * width > (data.len() - 1) * 4 {
            return false;
        }
        let mut found = false;
        for i in 0..n {
            // Both MIB rows contain only 32-bit words and bytes aligned to DWORD.
            let ptr = unsafe { data.as_ptr().add(1).cast::<u8>().add(i * width) };
            let (matches, local, process) = if family == AF_INET {
                let r = unsafe { &*ptr.cast::<MIB_TCPROW_OWNER_PID>() };
                (
                    r.dwLocalAddr == 0 || r.dwLocalAddr.to_ne_bytes() == [127, 0, 0, 1],
                    r.dwLocalPort,
                    r.dwOwningPid,
                )
            } else {
                let r = unsafe { &*ptr.cast::<MIB_TCP6ROW_OWNER_PID>() };
                (
                    r.ucLocalAddr == [0; 16]
                        || r.ucLocalAddr == std::net::Ipv4Addr::LOCALHOST.to_ipv6_mapped().octets(),
                    r.dwLocalPort,
                    r.dwOwningPid,
                )
            };
            if matches && u16::from_be(local as u16) == port {
                if process != pid {
                    return false;
                }
                found = true
            }
        }
        if found {
            return true;
        }
    }
    false
}
#[test]
fn checks_loopback_owner() {
    let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = server.local_addr().unwrap().port();
    assert!(owns_endpoint(std::process::id(), port));
    assert!(!owns_endpoint(0, port));
}
