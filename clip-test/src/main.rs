//! clip-test: distinguishes OpenClipboard(NULL) vs OpenClipboard(hwnd) under Wine.
//! Modes: write-null | write-hwnd | read-null | read-hwnd
//! Marker written to the clipboard: MARKER-CLIP-777 (UTF-16LE, CF_UNICODETEXT=13).
#![allow(non_snake_case)]

use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PeekMessageW, PostQuitMessage,
    RegisterClassW, ShowWindow, TranslateMessage, HCURSOR, HICON, MSG, PM_REMOVE, SW_SHOW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROY, WNDCLASSW,
};

const CF_UNICODETEXT: u32 = 13;
const MARKER: &str = "MARKER-CLIP-777";

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn pump_until(deadline: Instant) {
    while Instant::now() < deadline {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn make_window() -> windows::core::Result<HWND> {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name: Vec<u16> = "ClipTestWnd"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let class_name: &'static [u16] = Box::leak(class_name.into_boxed_slice());
        let mut wc = WNDCLASSW::default();
        wc.style = windows::Win32::UI::WindowsAndMessaging::WNDCLASS_STYLES(0);
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = HINSTANCE(hinst.0);
        wc.hIcon = HICON::default();
        wc.hCursor = HCURSOR::default();
        wc.lpszClassName = PCWSTR(class_name.as_ptr());
        let _ = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            w!("clip-test"),
            WINDOW_STYLE(0x00CF0000), // WS_OVERLAPPEDWINDOW
            100,
            100,
            320,
            160,
            None,
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )?;
        ShowWindow(hwnd, SW_SHOW);
        pump_until(Instant::now() + Duration::from_millis(500));
        Ok(hwnd)
    }
}

fn open_clip(hwnd: Option<HWND>) -> windows::core::Result<()> {
    unsafe { OpenClipboard(hwnd) }
}

fn write_marker(hwnd: Option<HWND>) -> windows::core::Result<()> {
    unsafe {
        open_clip(hwnd)?;
        let _ = EmptyClipboard();
        let units: Vec<u16> = MARKER.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(units.as_ptr() as *const u8, units.len() * 2);
        let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let locked = GlobalLock(global);
        if locked.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked as *mut u8, bytes.len());
        let _ = GlobalUnlock(global);
        let res = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(global.0)));
        let _ = CloseClipboard();
        res.map(|_| ())
    }
}

fn read_clip(hwnd: Option<HWND>) -> windows::core::Result<String> {
    unsafe {
        open_clip(hwnd)?;
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT)?;
            let hglobal = HGLOBAL(handle.0);
            let size = GlobalSize(hglobal);
            let locked = GlobalLock(hglobal);
            if locked.is_null() || size == 0 {
                return Err(windows::core::Error::from_thread());
            }
            let raw = std::slice::from_raw_parts(locked as *const u16, size / 2);
            let text = String::from_utf16_lossy(raw);
            let _ = GlobalUnlock(hglobal);
            Ok(text.trim_end_matches('\0').to_string())
        })();
        let _ = CloseClipboard();
        result
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let use_hwnd = mode.ends_with("-hwnd");
    let hwnd_opt: Option<HWND> = if use_hwnd {
        match make_window() {
            Ok(h) => Some(h),
            Err(e) => {
                eprintln!("[clip-test] make_window failed: {e:?}");
                std::process::exit(2);
            }
        }
    } else {
        None
    };
    let label = if use_hwnd { "hwnd" } else { "null" };

    match mode.as_str() {
        "write-null" | "write-hwnd" => match write_marker(hwnd_opt) {
            Ok(()) => {
                println!("[clip-test] write ({label}) OK, holding 20s");
                pump_until(Instant::now() + Duration::from_secs(20));
            }
            Err(e) => {
                eprintln!(
                    "[clip-test] write ({label}) FAILED: {e:?} code={:?}",
                    e.code()
                );
                std::process::exit(1);
            }
        },
        "read-null" | "read-hwnd" => match read_clip(hwnd_opt) {
            Ok(text) => println!("[clip-test] read ({label}) = [{text}]"),
            Err(e) => {
                eprintln!(
                    "[clip-test] read ({label}) FAILED: {e:?} code={:?}",
                    e.code()
                );
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!("usage: clip-test write-null|write-hwnd|read-null|read-hwnd");
            std::process::exit(2);
        }
    }
    // Reference GetMessageW to avoid an unused-import warning.
    let _ = GetMessageW;
}
