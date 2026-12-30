//! winprobe: list every top-level window with visibility, iconic state,
//! placement showCmd and style. Run it while the target app is alive;
//! window enumeration crosses process boundaries through the Wine server.
#![allow(non_snake_case)]

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowPlacement,
    GetWindowRect, GetWindowTextW, IsIconic, IsWindowVisible, GWL_STYLE, WINDOWPLACEMENT,
};

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut Vec<String>) };
    unsafe {
        let mut cls = [0u16; 128];
        let clen = GetClassNameW(hwnd, &mut cls);
        let class: String = if clen > 0 {
            String::from_utf16_lossy(&cls[..clen as usize])
        } else {
            String::new()
        };
        let mut title = [0u16; 128];
        let tlen = GetWindowTextW(hwnd, &mut title);
        let title: String = if tlen > 0 {
            String::from_utf16_lossy(&title[..tlen as usize])
        } else {
            String::new()
        };
        let mut rc = RECT::default();
        let _ = GetWindowRect(hwnd, &mut rc);
        let mut placement = WINDOWPLACEMENT::default();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        let show_cmd = if GetWindowPlacement(hwnd, &mut placement).is_ok() {
            placement.showCmd
        } else {
            u32::MAX
        };
        let mut cloaked: u32 = 0;
        let cloak_hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        out.push(format!(
            "hwnd={:#x} class={:?} title={:?} rect=({},{})-({},{}) visible={} iconic={} showCmd={} style={:#x} cloak_hr={:#x} cloaked={}",
            hwnd.0 as usize,
            class,
            title,
            rc.left,
            rc.top,
            rc.right,
            rc.bottom,
            IsWindowVisible(hwnd).as_bool(),
            IsIconic(hwnd).as_bool(),
            show_cmd,
            GetWindowLongW(hwnd, GWL_STYLE) as u32,
            cloak_hr.map(|()| 0u32).unwrap_or_else(|e| e.code().0 as u32),
            cloaked,
        ));
    }
    BOOL(1)
}

fn main() {
    let mut out: Vec<String> = Vec::new();
    let _ = unsafe { EnumWindows(Some(enum_proc), LPARAM((&mut out as *mut Vec<String>) as isize)) };
    for line in &out {
        println!("{line}");
    }
    println!("total={}", out.len());
    println!("foreground={:#x}", unsafe { GetForegroundWindow() }.0 as usize);
}
