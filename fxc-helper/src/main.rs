//! fxc-helper: minimal stand-in for fxc.exe used by the GPUI spike.
//! Accepts exactly the argument shape GPUI passes to fxc:
//!   /nologo /T <profile> /E <entry> /Fo <out> [/Od|/O3] [/Zi] <source.hlsl>
//! Compiles via D3DCompileFromFile and writes the DXBC blob to /Fo.
use std::ffi::CString;
use std::process::exit;

use windows::core::PCSTR;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompileFromFile;
use windows::Win32::Graphics::Direct3D::Fxc::{
    D3DCOMPILE_DEBUG, D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCOMPILE_SKIP_OPTIMIZATION,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut profile = String::new();
    let mut entry = String::new();
    let mut out_path = String::new();
    let mut source = String::new();
    let mut flags: u32 = 0;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "/T" => {
                i += 1;
                profile = args.get(i).cloned().unwrap_or_default();
            }
            "/E" => {
                i += 1;
                entry = args.get(i).cloned().unwrap_or_default();
            }
            "/Fo" => {
                i += 1;
                out_path = args.get(i).cloned().unwrap_or_default();
            }
            "/Od" => flags |= D3DCOMPILE_DEBUG | D3DCOMPILE_SKIP_OPTIMIZATION,
            "/O3" => flags |= D3DCOMPILE_OPTIMIZATION_LEVEL3,
            "/Zi" | "/nologo" => {}
            _ if a.to_ascii_lowercase().ends_with(".hlsl") => source = a.clone(),
            other => eprintln!("fxc-helper: ignoring unknown argument {other}"),
        }
        i += 1;
    }

    if profile.is_empty() || entry.is_empty() || out_path.is_empty() || source.is_empty() {
        eprintln!("fxc-helper: missing /T, /E, /Fo or source (args={args:?})");
        exit(2);
    }

    let mut wide_source: Vec<u16> = source.encode_utf16().chain(std::iter::once(0)).collect();
    let c_entry = CString::new(entry.as_str()).unwrap();
    let c_profile = CString::new(profile.as_str()).unwrap();

    let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
    let mut messages: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
    let result = unsafe {
        D3DCompileFromFile(
            windows::core::PCWSTR(wide_source.as_mut_ptr()),
            None,
            None,
            PCSTR(c_entry.as_ptr() as *const u8),
            PCSTR(c_profile.as_ptr() as *const u8),
            flags,
            0,
            &mut blob as *mut _,
            Some(&mut messages as *mut _),
        )
    };
    match result {
        Ok(()) => {
            let blob = blob.expect("D3DCompileFromFile returned Ok but blob is empty");
            if let Some(msg) = messages {
                let text = unsafe { blob_to_string(&msg) };
                eprint!("{text}");
            }
            let bytes = unsafe { blob_to_bytes(&blob) };
            std::fs::write(&out_path, &bytes).unwrap_or_else(|e| {
                eprintln!("fxc-helper: failed to write {out_path}: {e}");
                exit(1);
            });
            eprintln!(
                "fxc-helper: {entry} ({profile}) -> {out_path} ({} bytes)",
                bytes.len()
            );
        }
        Err(e) => {
            eprintln!("fxc-helper: D3DCompileFromFile failed for {entry}: {e}");
            exit(1);
        }
    }
}

unsafe fn blob_to_bytes(blob: &windows::Win32::Graphics::Direct3D::ID3DBlob) -> Vec<u8> {
    let size = blob.GetBufferSize() as usize;
    let ptr = blob.GetBufferPointer() as *const u8;
    unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec()
}

unsafe fn blob_to_string(blob: &windows::Win32::Graphics::Direct3D::ID3DBlob) -> String {
    let bytes = unsafe { blob_to_bytes(blob) };
    String::from_utf8_lossy(&bytes).into_owned()
}
