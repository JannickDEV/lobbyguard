//! Thin runtime binding to WinDivert 2.2 (WinDivert.dll + WinDivert64.sys).
//!
//! The DLL is loaded by absolute path from the exe's folder, so a stray
//! WinDivert.dll in the current directory can't be picked up instead.
//! If this process dies for any reason, Windows closes the handle and the
//! driver stops diverting: traffic fails open, nothing stays blocked.

use std::{
    ffi::{c_char, c_void, CString},
    io,
    path::Path,
};

use anyhow::{anyhow, bail, Context, Result};
use libloading::Library;

type Handle = *mut c_void;
const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;

const LAYER_NETWORK: u32 = 0;
const SHUTDOWN_BOTH: u32 = 3;
/// WINDIVERT_MTU_MAX
pub const MTU_MAX: usize = 40 + 0xFFFF;
pub const ERROR_NO_DATA: i32 = 232;

/// WINDIVERT_ADDRESS (80 bytes). Only the flag bits we need are decoded.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Address {
    raw: [u8; 80],
}

impl Address {
    pub fn zeroed() -> Self {
        Self { raw: [0; 80] }
    }

    fn flags(&self) -> u32 {
        // Layout: INT64 Timestamp, then UINT32 bitfield:
        // Layer:8 Event:8 Sniffed:1 Outbound:1 Loopback:1 Impostor:1 IPv6:1 ...
        u32::from_le_bytes([self.raw[8], self.raw[9], self.raw[10], self.raw[11]])
    }

    pub fn outbound(&self) -> bool {
        self.flags() & (1 << 17) != 0
    }
}

type OpenFn = unsafe extern "C" fn(*const c_char, u32, i16, u64) -> Handle;
type RecvFn = unsafe extern "C" fn(Handle, *mut c_void, u32, *mut u32, *mut Address) -> i32;
type SendFn = unsafe extern "C" fn(Handle, *const c_void, u32, *mut u32, *const Address) -> i32;
type ShutdownFn = unsafe extern "C" fn(Handle, u32) -> i32;
type CloseFn = unsafe extern "C" fn(Handle) -> i32;

pub struct WinDivert {
    handle: Handle,
    recv: RecvFn,
    send: SendFn,
    shutdown: ShutdownFn,
    close: CloseFn,
    // Must outlive the function pointers above.
    _lib: Library,
}

// WinDivert explicitly supports Recv/Send/Shutdown on one handle from
// several threads (Shutdown is how a blocked Recv is woken up).
unsafe impl Send for WinDivert {}
unsafe impl Sync for WinDivert {}

impl WinDivert {
    pub fn open(dir: &Path, filter: &str) -> Result<Self> {
        let dll = dir.join("WinDivert.dll");
        let sys = dir.join("WinDivert64.sys");
        for f in [&dll, &sys] {
            if !f.exists() {
                bail!(
                    "{} is missing, most likely removed by antivirus right after lobbyguard unpacked it. \
                     Allow lobbyguard's folder in your antivirus and press Retry.",
                    f.display()
                );
            }
        }

        unsafe {
            let lib = Library::new(&dll).with_context(|| format!("loading {}", dll.display()))?;
            let open: OpenFn = *lib.get(b"WinDivertOpen\0")?;
            let recv: RecvFn = *lib.get(b"WinDivertRecv\0")?;
            let send: SendFn = *lib.get(b"WinDivertSend\0")?;
            let shutdown: ShutdownFn = *lib.get(b"WinDivertShutdown\0")?;
            let close: CloseFn = *lib.get(b"WinDivertClose\0")?;

            let cfilter = CString::new(filter)?;
            let handle = open(cfilter.as_ptr(), LAYER_NETWORK, 0, 0);
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                let err = io::Error::last_os_error();
                return Err(anyhow!("{}", explain_open_error(&err)));
            }
            Ok(Self {
                handle,
                recv,
                send,
                shutdown,
                close,
                _lib: lib,
            })
        }
    }

    pub fn recv(&self, buf: &mut [u8], addr: &mut Address) -> io::Result<usize> {
        let mut len = 0u32;
        let ok = unsafe {
            (self.recv)(
                self.handle,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut len,
                addr,
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(len as usize)
        }
    }

    pub fn send(&self, pkt: &[u8], addr: &Address) -> io::Result<()> {
        let mut sent = 0u32;
        let ok = unsafe {
            (self.send)(
                self.handle,
                pkt.as_ptr().cast(),
                pkt.len() as u32,
                &mut sent,
                addr,
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Stops new packets from being queued and wakes a blocked `recv`.
    pub fn shutdown(&self) {
        unsafe {
            (self.shutdown)(self.handle, SHUTDOWN_BOTH);
        }
    }
}

impl Drop for WinDivert {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.handle);
        }
    }
}

pub fn filter_for_ports(ports: &[u16]) -> String {
    let ports: Vec<String> = ports
        .iter()
        .map(|p| format!("udp.SrcPort == {p} or udp.DstPort == {p}"))
        .collect();
    format!("ip and udp and not loopback and ({})", ports.join(" or "))
}

fn explain_open_error(err: &io::Error) -> String {
    let hint = match err.raw_os_error().unwrap_or(0) {
        2 => "the driver file WinDivert64.sys was not found next to WinDivert.dll.",
        5 => "access denied. Run lobbyguard as administrator.",
        87 => "invalid filter/parameters (check the `ports` list in config.toml).",
        577 => {
            "Windows rejected the driver signature. Make sure you use the official \
                WinDivert 2.2.2 x64 files and that test-signing tools haven't replaced them."
        }
        654 => {
            "a different WinDivert version is already loaded (for example by the old Guardian, \
                another firewall tool or a VPN tool). Close it, then run `sc stop WinDivert` \
                as admin, or reboot."
        }
        1060 => "the WinDivert service is being removed. Wait a few seconds and try again.",
        1275 => {
            "the driver was blocked from loading, by security software, Windows' vulnerable \
                 driver blocklist or an anti-cheat that is already running. Start lobbyguard \
                 *before* launching GTA V and check your antivirus."
        }
        1753 => "the Base Filtering Engine service is disabled. Enable the 'BFE' service.",
        _ => "unknown error.",
    };
    format!("could not open WinDivert ({err}): {hint}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_is_80_bytes() {
        assert_eq!(std::mem::size_of::<Address>(), 80);
    }

    #[test]
    fn outbound_bit() {
        let mut a = Address::zeroed();
        assert!(!a.outbound());
        a.raw[10] = 0b10; // bit 17 overall
        assert!(a.outbound());
    }

    #[test]
    fn filter_text() {
        assert_eq!(
            filter_for_ports(&[6672, 61455]),
            "ip and udp and not loopback and (udp.SrcPort == 6672 or udp.DstPort == 6672 \
             or udp.SrcPort == 61455 or udp.DstPort == 61455)"
        );
    }
}
