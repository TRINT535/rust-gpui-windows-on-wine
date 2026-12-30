//! Stub `directmanipulation.dll` for Wine: just enough for GPUI to create
//! windows. Every method GPUI calls is a no-op returning S_OK; gesture events
//! never fire (mouse/keyboard go through the regular WM_* paths, not DM).
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::Mutex;

use windows::core::{implement, Error, IUnknown, Interface, Ref, Result, BOOL, GUID, HRESULT};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::DirectManipulation::*;
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::WindowsAndMessaging::MSG;

fn e_notimpl() -> Error {
    Error::from_hresult(HRESULT(0x80004001u32 as i32))
}

unsafe fn fill<T: windows::core::Interface>(
    obj: T,
    riid: *const GUID,
    object: *mut *mut c_void,
) -> Result<()> {
    let unk: IUnknown = obj.cast()?;
    unsafe { unk.query(riid, object) }.ok()
}

// ---------------------------------------------------------------------------
// IDirectManipulationUpdateManager
// ---------------------------------------------------------------------------

#[implement(IDirectManipulationUpdateManager)]
struct UpdateManager;

impl IDirectManipulationUpdateManager_Impl for UpdateManager_Impl {
    fn RegisterWaitHandleCallback(
        &self,
        _handle: windows::Win32::Foundation::HANDLE,
        _eventhandler: Ref<'_, IDirectManipulationUpdateHandler>,
    ) -> Result<u32> {
        Ok(0)
    }

    fn UnregisterWaitHandleCallback(&self, _cookie: u32) -> Result<()> {
        Ok(())
    }

    fn Update(&self, _frameinfo: Ref<'_, IDirectManipulationFrameInfoProvider>) -> Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// IDirectManipulationViewport
// ---------------------------------------------------------------------------

#[implement(IDirectManipulationViewport)]
struct Viewport {
    rect: Mutex<RECT>,
}

impl IDirectManipulationViewport_Impl for Viewport_Impl {
    fn Enable(&self) -> Result<()> {
        Ok(())
    }
    fn Disable(&self) -> Result<()> {
        Ok(())
    }
    fn SetContact(&self, _pointerid: u32) -> Result<()> {
        Ok(())
    }
    fn ReleaseContact(&self, _pointerid: u32) -> Result<()> {
        Ok(())
    }
    fn ReleaseAllContacts(&self) -> Result<()> {
        Ok(())
    }
    fn GetStatus(&self) -> Result<DIRECTMANIPULATION_STATUS> {
        Ok(DIRECTMANIPULATION_ENABLED)
    }
    fn GetTag(&self, _riid: *const GUID, _object: *mut *mut c_void, _id: *mut u32) -> Result<()> {
        Ok(())
    }
    fn SetTag(&self, _object: Ref<'_, IUnknown>, _id: u32) -> Result<()> {
        Ok(())
    }
    fn GetViewportRect(&self) -> Result<RECT> {
        Ok(*self.rect.lock().unwrap())
    }
    fn SetViewportRect(&self, viewport: *const RECT) -> Result<()> {
        if !viewport.is_null() {
            *self.rect.lock().unwrap() = unsafe { *viewport };
        }
        Ok(())
    }
    fn ZoomToRect(
        &self,
        _left: f32,
        _top: f32,
        _right: f32,
        _bottom: f32,
        _animate: BOOL,
    ) -> Result<()> {
        Ok(())
    }
    fn SetViewportTransform(&self, _matrix: *const f32, _pointcount: u32) -> Result<()> {
        Ok(())
    }
    fn SyncDisplayTransform(&self, _matrix: *const f32, _pointcount: u32) -> Result<()> {
        Ok(())
    }
    fn GetPrimaryContent(&self, _riid: *const GUID, _object: *mut *mut c_void) -> Result<()> {
        Err(e_notimpl())
    }
    fn AddContent(&self, _content: Ref<'_, IDirectManipulationContent>) -> Result<()> {
        Ok(())
    }
    fn RemoveContent(&self, _content: Ref<'_, IDirectManipulationContent>) -> Result<()> {
        Ok(())
    }
    fn SetViewportOptions(&self, _options: DIRECTMANIPULATION_VIEWPORT_OPTIONS) -> Result<()> {
        Ok(())
    }
    fn AddConfiguration(&self, _configuration: DIRECTMANIPULATION_CONFIGURATION) -> Result<()> {
        Ok(())
    }
    fn RemoveConfiguration(&self, _configuration: DIRECTMANIPULATION_CONFIGURATION) -> Result<()> {
        Ok(())
    }
    fn ActivateConfiguration(
        &self,
        _configuration: DIRECTMANIPULATION_CONFIGURATION,
    ) -> Result<()> {
        Ok(())
    }
    fn SetManualGesture(
        &self,
        _configuration: DIRECTMANIPULATION_GESTURE_CONFIGURATION,
    ) -> Result<()> {
        Ok(())
    }
    fn SetChaining(&self, _enabledtypes: DIRECTMANIPULATION_MOTION_TYPES) -> Result<()> {
        Ok(())
    }
    fn AddEventHandler(
        &self,
        _window: HWND,
        _eventhandler: Ref<'_, IDirectManipulationViewportEventHandler>,
    ) -> Result<u32> {
        Ok(1)
    }
    fn RemoveEventHandler(&self, _cookie: u32) -> Result<()> {
        Ok(())
    }
    fn SetInputMode(&self, _mode: DIRECTMANIPULATION_INPUT_MODE) -> Result<()> {
        Ok(())
    }
    fn SetUpdateMode(&self, _mode: DIRECTMANIPULATION_INPUT_MODE) -> Result<()> {
        Ok(())
    }
    fn Stop(&self) -> Result<()> {
        Ok(())
    }
    fn Abandon(&self) -> Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// IDirectManipulationManager
// ---------------------------------------------------------------------------

#[implement(IDirectManipulationManager)]
struct Manager;

impl IDirectManipulationManager_Impl for Manager_Impl {
    fn Activate(&self, _window: HWND) -> Result<()> {
        Ok(())
    }
    fn Deactivate(&self, _window: HWND) -> Result<()> {
        Ok(())
    }
    fn RegisterHitTestTarget(
        &self,
        _window: HWND,
        _hittestwindow: HWND,
        _hit_type: DIRECTMANIPULATION_HITTEST_TYPE,
    ) -> Result<()> {
        Ok(())
    }
    fn ProcessInput(&self, _message: *const MSG) -> Result<BOOL> {
        Ok(BOOL(0))
    }
    fn GetUpdateManager(&self, riid: *const GUID, object: *mut *mut c_void) -> Result<()> {
        let upd: IDirectManipulationUpdateManager = UpdateManager.into();
        unsafe { fill(upd, riid, object) }
    }
    fn CreateViewport(
        &self,
        _frameinfo: Ref<'_, IDirectManipulationFrameInfoProvider>,
        _window: HWND,
        riid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        let vp: IDirectManipulationViewport = Viewport {
            rect: Mutex::new(RECT::default()),
        }
        .into();
        unsafe { fill(vp, riid, object) }
    }
    fn CreateContent(
        &self,
        _frameinfo: Ref<'_, IDirectManipulationFrameInfoProvider>,
        _clsid: *const GUID,
        _riid: *const GUID,
        _object: *mut *mut c_void,
    ) -> Result<()> {
        Err(e_notimpl())
    }
}

// ---------------------------------------------------------------------------
// Class factory + DLL exports
// ---------------------------------------------------------------------------

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        _punkouter: Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        let mgr: IDirectManipulationManager = Manager.into();
        unsafe { fill(mgr, riid, ppvobject) }
    }
    fn LockServer(&self, _flock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || *rclsid != DirectManipulationManager {
        return HRESULT(0x80040111u32 as i32); // CLASS_E_CLASSNOTAVAILABLE
    }
    let factory: IClassFactory = Factory.into();
    match unsafe { fill(factory, riid, ppv) } {
        Ok(()) => HRESULT(0),
        Err(e) => e.code(),
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    HRESULT(0)
}

#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    HRESULT(0)
}

#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    HRESULT(0)
}
