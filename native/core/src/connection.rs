//! The socket to Tokio (PROTOCOL.md) over Windows' own WinHTTP WebSocket API: connects, retries
//! every 5 s while Tokio isn't there, hands each message to the game and sends the replies back.
//! A receive and a send may run at once on different threads; each socket has one sender thread.

use crate::log;
use crate::log::Once;
use crate::protocol::SUBPROTOCOL;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::time::Duration;

type Handle = *mut c_void;

const RETRY: Duration = Duration::from_secs(5);
const MAX_MESSAGE: usize = 64 * 1024;
/// Tokio's close when another copy of the game took the socket.
pub const REPLACED: u16 = 4000;

/// A reply to send, or `None` to stop the sender thread.
pub type Outbox = Sender<Option<String>>;

const ACCESS_TYPE_NO_PROXY: u32 = 1;
const OPTION_UPGRADE_TO_WEB_SOCKET: u32 = 114;
const QUERY_STATUS_CODE: u32 = 19;
const QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const BINARY_FRAGMENT: u32 = 1;
const UTF8_MESSAGE: u32 = 2;
const UTF8_FRAGMENT: u32 = 3;
const CLOSE: u32 = 4;

extern "system" {
    fn LoadLibraryW(name: *const u16) -> Handle;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn GetLastError() -> u32;
    fn FormatMessageW(
        flags: u32,
        source: Handle,
        id: u32,
        lang: u32,
        buffer: *mut u16,
        size: u32,
        args: *mut c_void,
    ) -> u32;
}

macro_rules! winhttp {
    ($($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
        #[allow(non_snake_case)]
        struct WinHttp {
            module: Handle,
            $($name: unsafe extern "system" fn($($arg),*) -> $ret,)*
        }

        impl WinHttp {
            // From the system folder by its full path: the game's folder may hold BepInEx's winhttp.dll
            unsafe fn load() -> Option<WinHttp> {
                let mut dir = [0u16; 260];
                let n = GetSystemDirectoryW(dir.as_mut_ptr(), 260) as usize;
                let path: Vec<u16> = dir[..n].iter().copied().chain("\\winhttp.dll\0".encode_utf16()).collect();
                let module = LoadLibraryW(path.as_ptr());
                if module.is_null() {
                    return None;
                }
                Some(WinHttp {
                    module,
                    $($name: {
                        let f = crate::GetProcAddress(module, concat!(stringify!($name), "\0").as_ptr() as *const std::ffi::c_char);
                        if f.is_null() {
                            return None;
                        }
                        std::mem::transmute::<*mut c_void, unsafe extern "system" fn($($arg),*) -> $ret>(f)
                    },)*
                })
            }
        }
    };
}

winhttp! {
    WinHttpOpen: fn(*const u16, u32, *const u16, *const u16, u32) -> Handle;
    WinHttpConnect: fn(Handle, *const u16, u16, u32) -> Handle;
    WinHttpOpenRequest: fn(Handle, *const u16, *const u16, *const u16, *const u16, *const *const u16, u32) -> Handle;
    WinHttpSetTimeouts: fn(Handle, i32, i32, i32, i32) -> i32;
    WinHttpSetOption: fn(Handle, u32, *const c_void, u32) -> i32;
    WinHttpSendRequest: fn(Handle, *const u16, u32, *const c_void, u32, u32, usize) -> i32;
    WinHttpReceiveResponse: fn(Handle, *mut c_void) -> i32;
    WinHttpQueryHeaders: fn(Handle, u32, *const u16, *mut c_void, *mut u32, *mut u32) -> i32;
    WinHttpWebSocketCompleteUpgrade: fn(Handle, usize) -> Handle;
    WinHttpWebSocketSend: fn(Handle, u32, *const c_void, u32) -> u32;
    WinHttpWebSocketReceive: fn(Handle, *mut c_void, u32, *mut u32, *mut u32) -> u32;
    WinHttpWebSocketShutdown: fn(Handle, u16, *const c_void, u32) -> u32;
    WinHttpWebSocketQueryCloseStatus: fn(Handle, *mut u16, *mut c_void, u32, *mut u32) -> u32;
    WinHttpCloseHandle: fn(Handle) -> i32;
}

// Handles are used from the receive and the sender threads, which WinHTTP allows for one of each
unsafe impl Send for WinHttp {}
unsafe impl Sync for WinHttp {}

fn api() -> Option<&'static WinHttp> {
    static API: OnceLock<Option<WinHttp>> = OnceLock::new();
    API.get_or_init(|| unsafe { WinHttp::load() }).as_ref()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

// WinHTTP's own words for its error codes
fn error_text(code: u32) -> String {
    let mut buffer = [0u16; 512];
    let module = api().map_or(std::ptr::null_mut(), |w| w.module);
    // FROM_HMODULE | FROM_SYSTEM | IGNORE_INSERTS
    let n = unsafe {
        FormatMessageW(0x800 | 0x1000 | 0x200, module, code, 0, buffer.as_mut_ptr(), 512, std::ptr::null_mut())
    };
    let text = String::from_utf16_lossy(&buffer[..n as usize]);
    let text = text.trim();
    match text {
        "" => format!("error {code}."),
        t if t.ends_with('.') => t.to_string(),
        t => format!("{t}."),
    }
}

struct Socket(Handle);
unsafe impl Send for Socket {}

static CONNECTED: AtomicBool = AtomicBool::new(false);

/// Whether Tokio is there now, with this game on: what a mod changes for a stream only waits for it.
pub fn connected() -> bool {
    CONNECTED.load(Ordering::Relaxed)
}

/// Stays connected to Tokio, calling `handle` with each text message and an outbox for its replies.
/// Returns only after a 4000 close or if WinHTTP can't load.
pub fn run(address: &str, port: u16, game: &str, user_agent: &str, handle: impl Fn(&str, &Outbox)) {
    let Some(w) = api() else {
        log!("Can't load WinHTTP: not connecting to Tokio.");
        return;
    };
    let uri = format!("ws://{address}:{port}/{game}");
    log!("Connecting to Tokio at {uri}.");
    let session = unsafe {
        (w.WinHttpOpen)(wide(user_agent).as_ptr(), ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0)
    };
    if session.is_null() {
        log!("Can't open WinHTTP: {}", error_text(unsafe { GetLastError() }));
        return;
    }
    let failures = Once::new();
    loop {
        match unsafe { connect(w, session, address, port, game) } {
            Ok(socket) => {
                failures.reset();
                log!("Connected to Tokio at {uri}.");
                CONNECTED.store(true, Ordering::Relaxed);
                let closed = unsafe { serve(w, socket, &handle) };
                CONNECTED.store(false, Ordering::Relaxed);
                crate::jobs::stop();
                if closed == Some(REPLACED) {
                    // Retrying would take the socket back from the other copy, and the two would take turns
                    log!("Not reconnecting until the game restarts.");
                    return;
                }
            }
            Err(failure) => failures
                .log(&format!("Can't connect to Tokio at {uri}: {failure} Trying again every {} s.", RETRY.as_secs())),
        }
        std::thread::sleep(RETRY);
    }
}

unsafe fn connect(w: &WinHttp, session: Handle, address: &str, port: u16, game: &str) -> Result<Handle, String> {
    let last = || error_text(GetLastError());
    let connection = (w.WinHttpConnect)(session, wide(address).as_ptr(), port, 0);
    if connection.is_null() {
        return Err(last());
    }
    let request = (w.WinHttpOpenRequest)(
        connection,
        wide("GET").as_ptr(),
        wide(&format!("/{game}")).as_ptr(),
        std::ptr::null(),
        std::ptr::null(),
        std::ptr::null(),
        0,
    );
    let result = (|| {
        if request.is_null() {
            return Err(last());
        }
        // No receive timeout: it would end an idle socket
        (w.WinHttpSetTimeouts)(request, 5000, 5000, 5000, 0);
        if (w.WinHttpSetOption)(request, OPTION_UPGRADE_TO_WEB_SOCKET, std::ptr::null(), 0) == 0 {
            return Err(last());
        }
        let headers = wide(&format!("Sec-WebSocket-Protocol: {SUBPROTOCOL}"));
        if (w.WinHttpSendRequest)(request, headers.as_ptr(), u32::MAX, std::ptr::null(), 0, 0, 0) == 0
            || (w.WinHttpReceiveResponse)(request, std::ptr::null_mut()) == 0
        {
            return Err(last());
        }
        let mut status = 0u32;
        let mut size = 4u32;
        (w.WinHttpQueryHeaders)(
            request,
            QUERY_STATUS_CODE | QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut size,
            std::ptr::null_mut(),
        );
        if status != 101 {
            // 403 Origin, 404 not turned on in Tokio, 400 no subprotocol (PROTOCOL.md)
            return Err(format!("Tokio answered HTTP {status}."));
        }
        let socket = (w.WinHttpWebSocketCompleteUpgrade)(request, 0);
        if socket.is_null() {
            return Err(last());
        }
        Ok(socket)
    })();
    if !request.is_null() {
        (w.WinHttpCloseHandle)(request);
    }
    (w.WinHttpCloseHandle)(connection);
    result
}

/// Reads until the socket ends. Returns the close code Tokio sent, if it sent one.
unsafe fn serve(w: &'static WinHttp, socket: Handle, handle: &impl Fn(&str, &Outbox)) -> Option<u16> {
    let (outbox, inbox) = channel::<Option<String>>();
    let sending = Socket(socket);
    let sender = std::thread::spawn(move || {
        let socket = sending;
        // A failed send means the socket closed meanwhile: Tokio fails that request as dropped
        while let Ok(Some(text)) = inbox.recv() {
            (w.WinHttpWebSocketSend)(socket.0, UTF8_MESSAGE, text.as_ptr() as *const c_void, text.len() as u32);
        }
    });

    enum End {
        Lost,
        Closed(u16),
        TooBig,
    }
    let mut buffer = vec![0u8; 4096];
    let mut message = Vec::new();
    let end = loop {
        let (mut read, mut kind) = (0u32, 0u32);
        let error = (w.WinHttpWebSocketReceive)(
            socket,
            buffer.as_mut_ptr() as *mut c_void,
            buffer.len() as u32,
            &mut read,
            &mut kind,
        );
        if error != 0 {
            log!("Lost the connection to Tokio: {}", error_text(error));
            break End::Lost;
        }
        if kind == CLOSE {
            let (mut status, mut reason, mut length) = (0u16, [0u8; 123], 0u32);
            (w.WinHttpWebSocketQueryCloseStatus)(
                socket,
                &mut status,
                reason.as_mut_ptr() as *mut c_void,
                123,
                &mut length,
            );
            log!("Tokio closed the connection ({status}): {}", String::from_utf8_lossy(&reason[..length as usize]));
            break End::Closed(status);
        }
        message.extend_from_slice(&buffer[..read as usize]);
        if message.len() > MAX_MESSAGE {
            log!("Closed the connection: Tokio sent a message over {} KiB.", MAX_MESSAGE / 1024);
            break End::TooBig;
        }
        match kind {
            UTF8_MESSAGE => {
                handle(&String::from_utf8_lossy(&message), &outbox);
                message.clear();
            }
            // The fragment kinds are a message's parts before its last
            UTF8_FRAGMENT | BINARY_FRAGMENT => {}
            _ => message.clear(),
        }
    };

    // Our close frame mustn't overlap a send, so the sender stops first. It doesn't wait for Tokio's.
    let _ = outbox.send(None);
    let _ = sender.join();
    let code = match end {
        End::Closed(status) => {
            (w.WinHttpWebSocketShutdown)(socket, 1000, std::ptr::null(), 0);
            Some(status)
        }
        End::TooBig => {
            let reason = "Message too big.";
            (w.WinHttpWebSocketShutdown)(socket, 1009, reason.as_ptr() as *const c_void, reason.len() as u32);
            None
        }
        End::Lost => None,
    };
    (w.WinHttpCloseHandle)(socket);
    code
}
