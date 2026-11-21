//! Lenovo battery-threshold backend: registry state + \\.\IBMPmDrv IOCTLs.
//!
//! The driver is the Lenovo Power Manager kernel driver; the registry path is
//! Lenovo's own persistence schema, so the settings survive reboot without
//! this app running.
use std::io;

use std::mem::MaybeUninit;
use std::ptr;

use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_NONE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD, REG_SAM_FLAGS, REG_VALUE_TYPE,
};

const BASE: &str = r"SOFTWARE\WOW6432Node\Lenovo\PWRMGRV\ConfKeys\Data";

pub struct Status {
    pub enabled: bool,
    pub stop: u32,
    pub start: u32,
    pub battery_key: String,
    /// Shown in the status line when nothing could be read.
    pub error: Option<String>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn open_key(path: &str, access: REG_SAM_FLAGS) -> Result<HKEY, Error> {
    let mut key = MaybeUninit::<HKEY>::uninit();
    unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(wide(path).as_ptr()), None, access, key.as_mut_ptr()) }
        .ok()
        .map(|()| unsafe { key.assume_init() })
        .map_err(|e| Error(e.to_string()))
}

struct Key(HKEY);

impl Key {
    fn open(path: &str, access: REG_SAM_FLAGS) -> Result<Self, Error> {
        open_key(path, access).map(Key)
    }

    fn subkey_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for i in 0.. {
            let mut len = 512u32;
            let mut buf = vec![0u16; len as usize];
            let ok = unsafe {
                RegEnumKeyExW(
                    self.0,
                    i,
                    Some(windows::core::PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if ok.is_err() {
                break;
            }
            buf.truncate(len as usize);
            names.push(to_string(&buf));
        }
        names
    }

    fn get_dword(&self, name: &str) -> Option<u32> {
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut kind: REG_VALUE_TYPE = REG_DWORD;
        let ok = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(wide(name).as_ptr()),
                None,
                Some(&mut kind),
                Some(ptr::from_mut(&mut value).cast()),
                Some(&mut size),
            )
        };
        match ok.is_ok() && kind == REG_DWORD && size == 4 {
            true => Some(value),
            false => None,
        }
    }

    fn set_dword(&self, name: &str, value: u32) -> Result<(), Error> {
        unsafe {
            RegSetValueExW(self.0, PCWSTR(wide(name).as_ptr()), None, REG_DWORD, Some(&value.to_le_bytes()))
        }
        .ok()
        .map_err(|e| Error(e.to_string()))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn find_battery_key() -> Result<String, Error> {
    let base = Key::open(BASE, KEY_READ)?;
    for name in base.subkey_names() {
        let path = format!("{BASE}\\{name}");
        let sub = match Key::open(&path, KEY_READ) {
            Ok(k) => k,
            Err(_) => continue,
        };
        if sub.get_dword("ChargeStopPercentage").is_some() {
            return Ok(name);
        }
    }
    Err(Error("Konfigurasi baterai Lenovo tidak ditemukan".into()))
}

pub fn get_status() -> Status {
    let key = match find_battery_key() {
        Ok(k) => k,
        Err(e) => {
            return Status { enabled: false, stop: 80, start: 75, battery_key: String::new(), error: Some(e.to_string()) }
        }
    };
    let status = read_key(&key);
    Status { battery_key: key, ..status }
}

fn read_key(key: &str) -> Status {
    let k = match Key::open(&format!("{BASE}\\{key}"), KEY_READ) {
        Ok(k) => k,
        Err(e) => {
            return Status { enabled: false, stop: 80, start: 75, battery_key: String::new(), error: Some(e.to_string()) }
        }
    };
    let start = k.get_dword("ChargeStartPercentage");
    let stop = k.get_dword("ChargeStopPercentage").unwrap_or(80);
    let enabled = k.get_dword("ChargeStopControl").unwrap_or(0) != 0
        || k.get_dword("ChargeStartControl").unwrap_or(0) != 0;
    let start = start.filter(|s| *s > 0).unwrap_or_else(|| stop.saturating_sub(5).max(40));
    Status { enabled, stop, start, battery_key: key.to_owned(), error: None }
}

fn write_key(key: &str, start: u32, stop: u32, enabled: bool) -> Result<(), Error> {
    let k = Key::open(&format!("{BASE}\\{key}"), KEY_READ | KEY_WRITE)?;
    let on = u32::from(enabled);
    k.set_dword("ChargeStartControl", on)?;
    k.set_dword("ChargeStopControl", on)?;
    k.set_dword("ChargeStartPercentage", start)?;
    k.set_dword("ChargeStopPercentage", stop)?;
    Ok(())
}

const IOCTL_MODE: u32 = 0x22261C;
const IOCTL_START: u32 = 0x222630;
const IOCTL_STOP: u32 = 0x222638;
const DRIVER_PATH: &str = "\\\\.\\IBMPmDrv";
const SELECT_AUTO: u32 = 0x0000_0000;
const SELECT_THRESHOLD_BATT1: u32 = 0x0000_0101;

fn driver_ioctl(code: u32, payload: u32) -> Result<(), Error> {
    let path = wide(DRIVER_PATH);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
    }
    .map_err(|_| Error(format!("Tidak bisa membuka {DRIVER_PATH}: {}", io::Error::last_os_error())))?;
    let mut input = payload;
    let mut output = 0u32;
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            code,
            Some(ptr::from_mut(&mut input).cast()),
            4,
            Some(ptr::from_mut(&mut output).cast()),
            4,
            Some(ptr::from_mut(&mut returned)),
            None,
        )
    };
    let _ = unsafe { CloseHandle(handle) };
    if ok.is_err() {
        return Err(Error(format!("DeviceIoControl 0x{code:06X} gagal: {}", io::Error::last_os_error())));
    }
    if output & 0x8000_0000 != 0 {
        return Err(Error(format!("Driver menolak 0x{code:06X} (res=0x{output:08X})")));
    }
    Ok(())
}

pub fn set_on(stop: u32, start: u32) -> Result<String, Error> {
    let stop = stop.clamp(40, 100);
    let start = start.min(stop.saturating_sub(5)).clamp(20, 100);
    let key = find_battery_key()?;
    write_key(&key, start, stop, true)?;
    driver_ioctl(IOCTL_MODE, SELECT_THRESHOLD_BATT1)?;
    driver_ioctl(IOCTL_START, 0x0000_0100 | start)?;
    driver_ioctl(IOCTL_STOP, 0x0000_0100 | stop)?;
    Ok(format!("Batas pengisian aktif: mulai {start}%, berhenti di {stop}%"))
}

pub fn set_off() -> Result<String, Error> {
    if let Ok(key) = find_battery_key() {
        let current = read_key(&key);
        write_key(&key, current.start, current.stop, false)?;
    }
    driver_ioctl(IOCTL_MODE, SELECT_AUTO)?;
    Ok("Batas pengisian mati (mode auto)".into())
}

#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
