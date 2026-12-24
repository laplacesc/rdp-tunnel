#[cfg(windows)]
mod imp {
    use std::ffi::CString;
    use std::os::raw::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::sync::mpsc;
    use tracing::{debug, info, warn};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_IO_PENDING, GetLastError, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
        RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SESSION, WTSFreeMemory, WTSLogoffSession, WTSVirtualChannelClose,
        WTSVirtualChannelOpenEx,
        WTSVirtualChannelQuery, WTSVirtualFileHandle,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, ResetEvent, SetEvent, WaitForMultipleObjects,
    };
    use windows::core::{PCSTR, PCWSTR};

    /// Wraps a Windows HANDLE so it can be sent to blocking reader/writer threads.
    #[derive(Clone, Copy)]
    struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}
    unsafe impl Sync for SendHandle {}

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }

    /// Acquires a per-session named mutex so only one `win-agent` instance runs per RDP session.
    pub fn acquire_single_instance() -> Result<SingleInstanceGuard, String> {
        let name: Vec<u16> = "Local\\RdpTunnelWinAgentSingleton\0".encode_utf16().collect();
        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()))
                .map_err(|e| format!("CreateMutexW failed: {e}"))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Err("another win-agent instance is already running in this session".into());
            }
            Ok(SingleInstanceGuard { handle })
        }
    }

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0";
    const RUN_VAL_NAME: &str = "RdpTunnelAgent\0";

    /// Returns whether the HKCU\...\Run\RdpTunnelAgent autostart entry currently exists.
    pub fn is_hkcu_autorun_enabled() -> bool {
        let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
        let val_name: Vec<u16> = RUN_VAL_NAME.encode_utf16().collect();

        unsafe {
            let mut hkey = Default::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_QUERY_VALUE,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let exists = RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                None,
                None,
                None,
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            exists
        }
    }

    /// Installs or removes the HKCU\Software\Microsoft\Windows\CurrentVersion\Run autorun entry.
    pub fn set_hkcu_autorun(enable: bool, exe_path: &str) -> Result<(), String> {
        let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
        let val_name: Vec<u16> = RUN_VAL_NAME.encode_utf16().collect();

        unsafe {
            let mut hkey = Default::default();
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
            .ok()
            .map_err(|e| format!("RegOpenKeyExW failed: {e}"))?;

            let res = if enable {
                let cmd = format!("\"{exe_path}\"");
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * std::mem::size_of::<u16>(),
                );
                RegSetValueExW(
                    hkey,
                    PCWSTR(val_name.as_ptr()),
                    Some(0),
                    REG_SZ,
                    Some(bytes),
                )
                .ok()
                .map_err(|e| format!("RegSetValueExW failed: {e}"))
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
                Ok(())
            };

            let _ = RegCloseKey(hkey);
            res
        }
    }

    /// Opens the static virtual channel `channel_name` via WTSVirtualChannelOpenEx and spawns
    /// blocking reader & writer threads bridged into Tokio channels.
    /// Signs out the session this process runs in. Returns once Windows accepts the request, so
    /// the caller can still report the result.
    pub fn logoff_current_session() -> Result<(), String> {
        unsafe { WTSLogoffSession(None, WTS_CURRENT_SESSION, false) }.map_err(|e| e.to_string())
    }

    pub fn open_wts_channel(
        channel_name: &str,
    ) -> Result<
        (
            mpsc::UnboundedReceiver<Vec<u8>>,
            std::sync::mpsc::Sender<Vec<u8>>,
            WtsChannelGuard,
        ),
        String,
    > {
        let c_name = CString::new(channel_name).map_err(|e| e.to_string())?;
        let raw_handle = unsafe {
            // flags = 0 opens a Static Virtual Channel (SVC).
            WTSVirtualChannelOpenEx(WTS_CURRENT_SESSION, PCSTR(c_name.as_ptr() as *const u8), 0)
                .map_err(|e| format!("WTSVirtualChannelOpenEx('{channel_name}') failed: {e}"))?
        };
        if raw_handle.is_invalid() {
            return Err(format!("WTSVirtualChannelOpenEx('{channel_name}') returned invalid handle"));
        }

        // Query the underlying async file handle so we can run full-duplex OVERLAPPED
        // ReadFile + WriteFile without hitting WTSVirtualChannelRead's shared internal
        // OVERLAPPED race (which causes ERROR_IO_INCOMPLETE / heap corruption under load).
        let file_handle = unsafe {
            let mut ptr: *mut c_void = std::ptr::null_mut();
            let mut len: u32 = 0;
            if let Err(err) =
                WTSVirtualChannelQuery(raw_handle, WTSVirtualFileHandle, &mut ptr, &mut len)
            {
                let _ = WTSVirtualChannelClose(raw_handle);
                return Err(format!("WTSVirtualChannelQuery(FileHandle) failed: {err}"));
            }
            if ptr.is_null() || (len as usize) < std::mem::size_of::<HANDLE>() {
                if !ptr.is_null() {
                    WTSFreeMemory(ptr);
                }
                let _ = WTSVirtualChannelClose(raw_handle);
                return Err("WTSVirtualChannelQuery returned invalid handle buffer".into());
            }
            let h = *(ptr as *const HANDLE);
            WTSFreeMemory(ptr);
            h
        };
        if file_handle.is_invalid() {
            unsafe {
                let _ = WTSVirtualChannelClose(raw_handle);
            }
            return Err("WTSVirtualFileHandle is invalid".into());
        }

        let stop_event = unsafe {
            CreateEventW(None, true, false, PCWSTR::null()).map_err(|e| {
                let _ = WTSVirtualChannelClose(raw_handle);
                format!("CreateEventW(stop) failed: {e}")
            })?
        };

        info!(channel = channel_name, "opened WTS static virtual channel (overlapped file handle)");
        let wts_h = SendHandle(raw_handle);
        let file_h = SendHandle(file_handle);
        let stop_h = SendHandle(stop_event);
        let closed = Arc::new(AtomicBool::new(false));

        let (in_tx, in_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (out_tx, out_rx) = std::sync::mpsc::channel::<Vec<u8>>();

        // Dedicated OVERLAPPED ReadFile thread
        let rd_closed = Arc::clone(&closed);
        let rd_file = file_h;
        let rd_stop = stop_h;
        let rd_thread = std::thread::Builder::new()
            .name("wts-reader".into())
            .spawn(move || {
                let file_h = rd_file;
                let stop_h = rd_stop;
                let Ok(io_ev) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
                    warn!("CreateEventW(read) failed");
                    return;
                };
                // MS-RDPBCGR SVC chunks are <= 16256 B; 64 KiB leaves ample headroom.
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    if rd_closed.load(Ordering::Acquire) {
                        break;
                    }
                    unsafe {
                        let _ = ResetEvent(io_ev);
                    }
                    let mut ov = OVERLAPPED::default();
                    ov.hEvent = io_ev;
                    let mut read_bytes: u32 = 0;
                    let immediate = unsafe { ReadFile(file_h.0, Some(&mut buf), Some(&mut read_bytes), Some(&mut ov)) };
                    let io_ok = match immediate {
                        Ok(()) => true,
                        Err(err) if (err.code().0 as u32) & 0xFFFF == ERROR_IO_PENDING.0 => {
                            let handles = [io_ev, stop_h.0];
                            let wait = unsafe { WaitForMultipleObjects(&handles, false, u32::MAX) };
                            if wait == WAIT_OBJECT_0 {
                                match unsafe { GetOverlappedResult(file_h.0, &ov, &mut read_bytes, false) } {
                                    Ok(()) => true,
                                    Err(err) => {
                                        warn!(%err, "WTS ReadFile GetOverlappedResult ended");
                                        false
                                    }
                                }
                            } else {
                                // Stop signaled: cancel our pending read before freeing `buf`/`ov`.
                                unsafe {
                                    let _ = CancelIoEx(file_h.0, Some(&ov));
                                    let mut dummy = 0u32;
                                    let _ = GetOverlappedResult(file_h.0, &ov, &mut dummy, true);
                                }
                                false
                            }
                        }
                        Err(err) => {
                            warn!(%err, "WTS ReadFile ended");
                            false
                        }
                    };
                    if !io_ok {
                        break;
                    }
                    if read_bytes > 0 {
                        if in_tx.send(buf[..read_bytes as usize].to_vec()).is_err() {
                            break;
                        }
                    }
                }
                unsafe {
                    let _ = CloseHandle(io_ev);
                }
            })
            .map_err(|e| {
                unsafe {
                    let _ = CloseHandle(stop_event);
                    let _ = WTSVirtualChannelClose(raw_handle);
                }
                format!("spawn wts-reader failed: {e}")
            })?;

        // Dedicated OVERLAPPED WriteFile thread
        let wr_closed = Arc::clone(&closed);
        let wr_file = file_h;
        let wr_stop = stop_h;
        let wr_spawn = std::thread::Builder::new()
            .name("wts-writer".into())
            .spawn(move || {
                let file_h = wr_file;
                let stop_h = wr_stop;
                let Ok(io_ev) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
                    warn!("CreateEventW(write) failed");
                    return;
                };
                while let Ok(chunk) = out_rx.recv() {
                    if wr_closed.load(Ordering::Acquire) {
                        break;
                    }
                    let mut offset = 0usize;
                    while offset < chunk.len() {
                        unsafe {
                            let _ = ResetEvent(io_ev);
                        }
                        let mut ov = OVERLAPPED::default();
                        ov.hEvent = io_ev;
                        let mut written: u32 = 0;
                        let slice = &chunk[offset..];
                        let immediate = unsafe {
                            WriteFile(file_h.0, Some(slice), Some(&mut written), Some(&mut ov))
                        };
                        let ok = match immediate {
                            Ok(()) => true,
                            Err(err) if (err.code().0 as u32) & 0xFFFF == ERROR_IO_PENDING.0 => {
                                let handles = [io_ev, stop_h.0];
                                let wait =
                                    unsafe { WaitForMultipleObjects(&handles, false, u32::MAX) };
                                if wait == WAIT_OBJECT_0 {
                                    match unsafe {
                                        GetOverlappedResult(file_h.0, &ov, &mut written, false)
                                    } {
                                        Ok(()) => true,
                                        Err(err) => {
                                            debug!(%err, "WTS WriteFile GetOverlappedResult failed");
                                            false
                                        }
                                    }
                                } else {
                                    unsafe {
                                        let _ = CancelIoEx(file_h.0, Some(&ov));
                                        let mut dummy = 0u32;
                                        let _ = GetOverlappedResult(file_h.0, &ov, &mut dummy, true);
                                    }
                                    false
                                }
                            }
                            Err(err) => {
                                debug!(%err, "WTS WriteFile failed");
                                false
                            }
                        };
                        if !ok || written == 0 {
                            unsafe {
                                let _ = CloseHandle(io_ev);
                            }
                            return;
                        }
                        offset += written as usize;
                    }
                }
                unsafe {
                    let _ = CloseHandle(io_ev);
                }
            });
        let wr_thread = match wr_spawn {
            Ok(t) => t,
            Err(e) => {
                closed.store(true, Ordering::Release);
                unsafe {
                    let _ = SetEvent(stop_event);
                    let _ = CancelIoEx(file_handle, None);
                }
                let _ = rd_thread.join();
                unsafe {
                    let _ = CloseHandle(stop_event);
                    let _ = WTSVirtualChannelClose(raw_handle);
                }
                return Err(format!("spawn wts-writer failed: {e}"));
            }
        };

        Ok((
            in_rx,
            out_tx,
            WtsChannelGuard {
                wts_handle: wts_h,
                file_handle: file_h,
                stop_event: stop_h,
                closed,
                rd_thread: Some(rd_thread),
                wr_thread: Some(wr_thread),
            },
        ))
    }

    pub struct WtsChannelGuard {
        wts_handle: SendHandle,
        file_handle: SendHandle,
        stop_event: SendHandle,
        closed: Arc<AtomicBool>,
        rd_thread: Option<std::thread::JoinHandle<()>>,
        wr_thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for WtsChannelGuard {
        fn drop(&mut self) {
            self.closed.store(true, Ordering::Release);
            unsafe {
                let _ = SetEvent(self.stop_event.0);
                let _ = CancelIoEx(self.file_handle.0, None);
            }
            if let Some(t) = self.rd_thread.take() {
                let _ = t.join();
            }
            if let Some(t) = self.wr_thread.take() {
                let _ = t.join();
            }
            unsafe {
                let _ = CloseHandle(self.stop_event.0);
                let _ = WTSVirtualChannelClose(self.wts_handle.0);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use tokio::sync::mpsc;

    pub struct SingleInstanceGuard;
    pub struct WtsChannelGuard;

    pub fn acquire_single_instance() -> Result<SingleInstanceGuard, String> {
        Ok(SingleInstanceGuard)
    }

    pub fn is_hkcu_autorun_enabled() -> bool {
        false
    }

    pub fn set_hkcu_autorun(_enable: bool, _exe_path: &str) -> Result<(), String> {
        Err("HKCU autorun is only supported on Windows".into())
    }

    pub fn logoff_current_session() -> Result<(), String> {
        Err("sign-out is only supported on Windows".into())
    }

    pub fn open_wts_channel(
        _channel_name: &str,
    ) -> Result<
        (
            mpsc::UnboundedReceiver<Vec<u8>>,
            std::sync::mpsc::Sender<Vec<u8>>,
            WtsChannelGuard,
        ),
        String,
    > {
        Err("WTS virtual channels are only available on Windows".into())
    }
}

pub use imp::{
    acquire_single_instance, is_hkcu_autorun_enabled, logoff_current_session, open_wts_channel,
    set_hkcu_autorun,
};
