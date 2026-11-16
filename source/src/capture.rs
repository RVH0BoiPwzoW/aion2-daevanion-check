//! Receive-only Npcap runner. All adapters (including loopback) are opened by default,
//! with five-second hot-plug discovery and promiscuous/non-promiscuous fallback.
use libloading::Library;
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

#[repr(C)]
struct Device {
    next: *mut Device,
    name: *mut c_char,
    description: *mut c_char,
    addresses: *mut c_void,
    flags: u32,
}
#[repr(C)]
struct Address {
    next: *mut Address,
    addr: *const SockAddr,
    netmask: *const SockAddr,
    broadcast: *const SockAddr,
    destination: *const SockAddr,
}
#[repr(C)]
struct SockAddr {
    family: u16,
    port: u16,
    ip: [u8; 4],
    padding: [u8; 8],
}
#[repr(C)]
struct TimeVal {
    sec: i32,
    micros: i32,
}
#[repr(C)]
struct Header {
    time: TimeVal,
    caplen: u32,
    len: u32,
}
#[repr(C)]
struct Program {
    len: u32,
    insns: *mut c_void,
}
type Find = unsafe extern "C" fn(*mut *mut Device, *mut c_char) -> c_int;
type Free = unsafe extern "C" fn(*mut Device);
type Open = unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, *mut c_char) -> *mut c_void;
type Close = unsafe extern "C" fn(*mut c_void);
type Next = unsafe extern "C" fn(*mut c_void, *mut *const Header, *mut *const u8) -> c_int;
type Compile = unsafe extern "C" fn(*mut c_void, *mut Program, *const c_char, c_int, u32) -> c_int;
type SetFilter = unsafe extern "C" fn(*mut c_void, *mut Program) -> c_int;
type FreeCode = unsafe extern "C" fn(*mut Program);
type Link = unsafe extern "C" fn(*mut c_void) -> c_int;
type Error = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type NonBlock = unsafe extern "C" fn(*mut c_void, c_int, *mut c_char) -> c_int;
struct Api {
    _library: Library,
    find: Find,
    free: Free,
    open: Open,
    close: Close,
    next: Next,
    compile: Compile,
    filter: SetFilter,
    free_code: FreeCode,
    link: Link,
    error: Error,
    nonblock: NonBlock,
}
impl Api {
    fn load() -> Result<Self, String> {
        #[cfg(windows)]
        let lib = {
            let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let path = std::path::Path::new(&windows).join("System32/Npcap/wpcap.dll");
            unsafe {
                libloading::os::windows::Library::load_with_flags(&path, 0x00000100 | 0x00001000)
            }
            .map(Library::from)
            .map_err(|e| {
                format!("Npcap을 불러오지 못했습니다. Npcap 설치·권한을 확인하세요: {e}")
            })?
        };
        #[cfg(not(windows))]
        let lib = unsafe { Library::new("libpcap.so") }.map_err(|e| e.to_string())?;
        // Symbols are copied function pointers; the library stays loaded for their lifetime.
        unsafe {
            Ok(Self {
                find: *lib.get(b"pcap_findalldevs\0").map_err(|e| e.to_string())?,
                free: *lib.get(b"pcap_freealldevs\0").map_err(|e| e.to_string())?,
                open: *lib.get(b"pcap_open_live\0").map_err(|e| e.to_string())?,
                close: *lib.get(b"pcap_close\0").map_err(|e| e.to_string())?,
                next: *lib.get(b"pcap_next_ex\0").map_err(|e| e.to_string())?,
                compile: *lib.get(b"pcap_compile\0").map_err(|e| e.to_string())?,
                filter: *lib.get(b"pcap_setfilter\0").map_err(|e| e.to_string())?,
                free_code: *lib.get(b"pcap_freecode\0").map_err(|e| e.to_string())?,
                link: *lib.get(b"pcap_datalink\0").map_err(|e| e.to_string())?,
                error: *lib.get(b"pcap_geterr\0").map_err(|e| e.to_string())?,
                nonblock: *lib.get(b"pcap_setnonblock\0").map_err(|e| e.to_string())?,
                _library: lib,
            })
        }
    }
    fn devices(&self) -> Result<Vec<Value>, String> {
        let mut first = std::ptr::null_mut();
        let mut error = [0 as c_char; 256];
        if unsafe { (self.find)(&mut first, error.as_mut_ptr()) } != 0 {
            return Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                .to_string_lossy()
                .into());
        }
        let mut results = vec![];
        let mut current = first;
        unsafe {
            while let Some(device) = current.as_ref() {
                if !device.name.is_null() {
                    let id = CStr::from_ptr(device.name).to_string_lossy().to_string();
                    let name = if device.description.is_null() {
                        id.clone()
                    } else {
                        CStr::from_ptr(device.description)
                            .to_string_lossy()
                            .to_string()
                    };
                    let mut ipv4 = vec![];
                    let mut address = device.addresses as *mut Address;
                    while let Some(entry) = address.as_ref() {
                        if let Some(addr) = entry.addr.as_ref() {
                            if addr.family == 2 && addr.ip[0] != 127 && addr.ip[..2] != [169, 254] {
                                ipv4.push(format!(
                                    "{}.{}.{}.{}",
                                    addr.ip[0], addr.ip[1], addr.ip[2], addr.ip[3]
                                ));
                            }
                        }
                        address = entry.next;
                    }
                    results.push(json!({"id":id,"name":name,"flags":device.flags,"ipv4":ipv4}));
                }
                current = device.next;
            }
            (self.free)(first);
        }
        Ok(results)
    }
}
pub const CAPTURE_FILTER: &str = "ip and tcp src port 13328";
pub const REENUM_INTERVAL_MS: u64 = 5000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcapConfig {
    pub timeout_ms: i32,
    pub snapshot_size: i32,
}
impl Default for NpcapConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 10,
            snapshot_size: 65536,
        }
    }
}
pub struct Runner {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
struct CaptureHandle<'a> {
    api: &'a Api,
    raw: *mut c_void,
    link: u32,
    name: String,
}
impl Drop for CaptureHandle<'_> {
    fn drop(&mut self) {
        unsafe { (self.api.close)(self.raw) }
    }
}
impl Api {
    fn open_capture(&self, name: &str, config: NpcapConfig) -> Result<CaptureHandle<'_>, String> {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let mut error = [0 as c_char; 256];
        let mut raw = std::ptr::null_mut();
        for promiscuous in [1, 0] {
            raw = unsafe {
                (self.open)(
                    cname.as_ptr(),
                    config.snapshot_size,
                    promiscuous,
                    config.timeout_ms,
                    error.as_mut_ptr(),
                )
            };
            if !raw.is_null() {
                break;
            }
        }
        if raw.is_null() {
            return Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                .to_string_lossy()
                .into());
        }
        let handle = CaptureHandle {
            api: self,
            raw,
            link: unsafe { (self.link)(raw) } as u32,
            name: name.to_owned(),
        };
        let filter = CString::new(CAPTURE_FILTER).unwrap();
        let mut program = Program {
            len: 0,
            insns: std::ptr::null_mut(),
        };
        if unsafe { (self.compile)(raw, &mut program, filter.as_ptr(), 1, u32::MAX) } != 0 {
            return Err(self.error_text(raw));
        }
        let result = unsafe { (self.filter)(raw, &mut program) };
        unsafe { (self.free_code)(&mut program) };
        if result != 0 {
            return Err(self.error_text(raw));
        }
        if unsafe { (self.nonblock)(raw, 1, error.as_mut_ptr()) } != 0 {
            return Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                .to_string_lossy()
                .into());
        }
        Ok(handle)
    }
    fn error_text(&self, raw: *mut c_void) -> String {
        let ptr = unsafe { (self.error)(raw) };
        if ptr.is_null() {
            "Npcap 수신 오류".into()
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into()
        }
    }
}
fn selected_names(devices: &[Value], selected: &str) -> Vec<String> {
    if !selected.is_empty() {
        return vec![selected.to_owned()];
    }
    devices
        .iter()
        .filter_map(|d| d["id"].as_str())
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect()
}
impl Runner {
    /// An empty interface captures every Npcap device, including loopback/VPN. An
    /// explicit device id limits capture to it and still retries a failed open.
    pub fn start(
        interface: String,
        receive: impl FnMut(&[u8], u32, i64) + Send + 'static,
        status: impl FnMut(String) + Send + 'static,
    ) -> Self {
        Self::start_with_config(interface, NpcapConfig::default(), receive, status)
    }
    pub fn start_with_config(
        interface: String,
        config: NpcapConfig,
        mut receive: impl FnMut(&[u8], u32, i64) + Send + 'static,
        mut status: impl FnMut(String) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let ending = stop.clone();
        let worker = thread::spawn(move || {
            let api = match Api::load() {
                Ok(api) => api,
                Err(error) => {
                    status(format!("Npcap 오류: {error}"));
                    return;
                }
            };
            let mut handles: Vec<CaptureHandle<'_>> = vec![];
            let mut next_enum = std::time::Instant::now();
            while !ending.load(Ordering::Relaxed) {
                if std::time::Instant::now() >= next_enum {
                    match api.devices() {
                        Ok(devices) => {
                            for name in selected_names(&devices, &interface) {
                                if ending.load(Ordering::Relaxed) {
                                    break;
                                }
                                if handles.iter().any(|h| h.name == name) {
                                    continue;
                                }
                                match api.open_capture(&name, config) {
                                    Ok(h) => {
                                        status(format!("Npcap 수신 중 · {name}"));
                                        handles.push(h);
                                    }
                                    Err(error) => {
                                        status(format!("Npcap 어댑터 오류 · {name}: {error}"))
                                    }
                                }
                            }
                        }
                        Err(error) => status(format!("Npcap 어댑터 열거 오류: {error}")),
                    }
                    next_enum = std::time::Instant::now()
                        + std::time::Duration::from_millis(REENUM_INTERVAL_MS);
                }
                let mut received = false;
                let mut index = 0;
                while index < handles.len() && !ending.load(Ordering::Relaxed) {
                    let h = &handles[index];
                    let mut failed = false;
                    // A busy adapter cannot starve other adapters, hot-plug checks or stop.
                    for _ in 0..256 {
                        if ending.load(Ordering::Relaxed) {
                            break;
                        }
                        let mut header = std::ptr::null();
                        let mut packet = std::ptr::null();
                        let code = unsafe { (api.next)(h.raw, &mut header, &mut packet) };
                        if code == 0 {
                            break;
                        }
                        if code < 0 {
                            status(format!(
                                "Npcap 어댑터 수신 오류 · {}: {}",
                                h.name,
                                api.error_text(h.raw)
                            ));
                            failed = true;
                            break;
                        }
                        if let Some(header) = unsafe { header.as_ref() } {
                            if header.caplen <= config.snapshot_size as u32
                                && header.caplen <= 16 * 1024 * 1024
                                && !packet.is_null()
                            {
                                let bytes = unsafe {
                                    std::slice::from_raw_parts(packet, header.caplen as usize)
                                };
                                let timestamp_us =
                                    header.time.sec as i64 * 1000000 + header.time.micros as i64;
                                receive(bytes, h.link, timestamp_us);
                                received = true;
                            }
                        }
                    }
                    if failed {
                        handles.remove(index);
                    } else {
                        index += 1;
                    }
                }
                if !received {
                    thread::sleep(std::time::Duration::from_millis(2));
                }
            }
        });
        Self {
            stop,
            thread: Some(worker),
        }
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}
impl Drop for Runner {
    fn drop(&mut self) {
        self.stop();
    }
}
