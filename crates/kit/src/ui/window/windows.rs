//! On Windows the editor is a child window, whose messages arrive in `wnd_proc`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use vst3::Steinberg::*;
use vst3::Class;
use windows_sys::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    ScreenToClient, StretchDIBits,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{Content, SMALLEST, SharedContent, answer, dialogs, install, scaled};
use crate::About;
use crate::edits::Edits;
use crate::ui::paint::Fonts;
use crate::ui::{Changed, Editor};

/// Every plugin registers its own window class.
fn class_name(about: &About) -> Vec<u16> {
    wide(&format!("Ghostnote{}Editor", about.short))
}

const WM_MOUSELEAVE: u32 = 0x02A3;
/// Posted to ourselves when a button was clicked that opens a dialog.
const WM_REQUEST: u32 = WM_APP + 1;
const TIMER: usize = 1;

/// The `IPlugView` handed to the host.
pub struct EditorView {
    about: &'static About,
    content: SharedContent,
    hwnd: Cell<HWND>,
    size: Cell<(i32, i32)>,
    sized_by_host: Cell<bool>,
}

impl Class for EditorView {
    type Interfaces = (IPlugView, IPlugViewContentScaleSupport);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The module this code is in: the plugin, not the host's executable.
fn module() -> HMODULE {
    let mut h = std::ptr::null_mut();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    unsafe { GetModuleHandleExW(flags, wnd_proc as *const () as *const u16, &mut h) };
    h
}

fn register(about: &About) {
    let name = class_name(about);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: module(),
        hIcon: std::ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    // Fails harmlessly when another instance has already registered it.
    unsafe { RegisterClassExW(&class) };
}

/// Forgets the window class before the plugin is unloaded.
pub fn unregister(about: &About) {
    unsafe { UnregisterClassW(class_name(about).as_ptr(), module()) };
}

impl EditorView {
    pub fn new(about: &'static About, edits: Edits) -> Option<Self> {
        let editor = Editor::new(about, edits, Fonts::system(), about.folder().as_deref());
        let size = scaled(unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0);
        Some(Self {
            about,
            content: Content::new(editor, size),
            hwnd: Cell::new(std::ptr::null_mut()),
            size: Cell::new(size),
            sized_by_host: Cell::new(false),
        })
    }

    fn resize(&self, w: i32, h: i32) {
        self.size.set((w, h));
        let hwnd = self.hwnd.get();
        if !hwnd.is_null() {
            unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
    }

    fn close(&self) {
        let hwnd = self.hwnd.replace(std::ptr::null_mut());
        if !hwnd.is_null() {
            unsafe { DestroyWindow(hwnd) };
        }
    }
}

impl Drop for EditorView {
    fn drop(&mut self) {
        self.close();
    }
}

impl IPlugViewTrait for EditorView {
    unsafe fn isPlatformTypeSupported(&self, kind: FIDString) -> tresult {
        let hwnd = !kind.is_null()
            && unsafe { std::ffi::CStr::from_ptr(kind) == std::ffi::CStr::from_ptr(kPlatformTypeHWND) };
        if hwnd { kResultTrue } else { kResultFalse }
    }

    unsafe fn attached(&self, parent: *mut c_void, kind: FIDString) -> tresult {
        if parent.is_null() || unsafe { self.isPlatformTypeSupported(kind) } != kResultTrue || !self.hwnd.get().is_null() {
            return kResultFalse;
        }
        register(self.about);
        let parent = parent as HWND;
        if !self.sized_by_host.get() {
            self.size.set(scaled(unsafe { GetDpiForWindow(parent) }.max(96) as f32 / 96.0));
        }
        let (w, h) = self.size.get();
        // The window owns a reference to the content, returned in WM_NCDESTROY.
        let content = Rc::into_raw(Rc::clone(&self.content));
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name(self.about).as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                w,
                h,
                parent,
                std::ptr::null_mut(),
                module(),
                content as *const c_void,
            )
        };
        if hwnd.is_null() {
            return kResultFalse;
        }
        self.hwnd.set(hwnd);
        unsafe {
            SetTimer(hwnd, TIMER, 16, None);
            DragAcceptFiles(hwnd, 1);
        }
        kResultOk
    }

    unsafe fn removed(&self) -> tresult {
        self.close();
        kResultOk
    }

    unsafe fn onWheel(&self, _distance: f32) -> tresult {
        kResultFalse
    }

    unsafe fn onKeyDown(&self, _key: char16, _code: int16, _modifiers: int16) -> tresult {
        kResultFalse
    }

    unsafe fn onKeyUp(&self, _key: char16, _code: int16, _modifiers: int16) -> tresult {
        kResultFalse
    }

    unsafe fn getSize(&self, size: *mut ViewRect) -> tresult {
        let Some(r) = (unsafe { size.as_mut() }) else { return kInvalidArgument };
        let (w, h) = self.size.get();
        *r = ViewRect { left: 0, top: 0, right: w, bottom: h };
        kResultOk
    }

    unsafe fn onSize(&self, size: *mut ViewRect) -> tresult {
        let Some(r) = (unsafe { size.as_ref() }) else { return kInvalidArgument };
        self.sized_by_host.set(true);
        self.resize(r.right - r.left, r.bottom - r.top);
        kResultOk
    }

    unsafe fn onFocus(&self, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setFrame(&self, _frame: *mut IPlugFrame) -> tresult {
        kResultOk
    }

    unsafe fn canResize(&self) -> tresult {
        kResultTrue
    }

    unsafe fn checkSizeConstraint(&self, rect: *mut ViewRect) -> tresult {
        let Some(r) = (unsafe { rect.as_mut() }) else { return kInvalidArgument };
        // Any shape works (the picture is centred); it just has to stay readable.
        let (w, h) = scaled(SMALLEST);
        r.right = r.left + (r.right - r.left).max(w);
        r.bottom = r.top + (r.bottom - r.top).max(h);
        kResultTrue
    }
}

impl IPlugViewContentScaleSupportTrait for EditorView {
    unsafe fn setContentScaleFactor(&self, factor: IPlugViewContentScaleSupport_::ScaleFactor) -> tresult {
        if !(0.5..=8.0).contains(&factor) {
            return kInvalidArgument;
        }
        let (w, h) = scaled(factor);
        self.resize(w, h);
        self.sized_by_host.set(true);
        kResultOk
    }
}

impl Content {
    fn paint(&mut self, hwnd: HWND) {
        let (w, h) = self.size;
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let dc = unsafe { BeginPaint(hwnd, &mut ps) };
        if self.compose() {
            let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negative: the first row is the top one.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..info.bmiHeader
            };
            let bits = self.pixels.as_ptr() as *const c_void;
            unsafe { StretchDIBits(dc, 0, 0, w, h, 0, 0, w, h, bits, &info, DIB_RGB_COLORS, SRCCOPY) };
        }
        unsafe { EndPaint(hwnd, &ps) };
    }

    fn invalidate(&self, hwnd: HWND, changed: Changed) {
        match changed {
            Changed::Nothing => {}
            Changed::All => unsafe {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            },
            Changed::Motion => unsafe {
                for [left, top, right, bottom] in self.moving() {
                    InvalidateRect(hwnd, &RECT { left, top, right, bottom }, 0);
                }
            },
        }
    }
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32)
}

fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, content: &SharedContent) -> Option<LRESULT> {
    let shift = || unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    // Telling the host about a change can make it send this window another message before the
    // first is done; those are left to Windows.
    let mut c = content.try_borrow_mut().ok()?;
    match msg {
        WM_REQUEST => {
            drop(c);
            answer(hwnd, content);
        }
        WM_DROPFILES => {
            drop(c);
            install(content, &dialogs::dropped(wp as HDROP));
        }
        WM_PAINT => c.paint(hwnd),
        WM_ERASEBKGND => return Some(1),
        WM_TIMER => {
            let changed = c.editor.tick();
            c.invalidate(hwnd, changed);
        }
        WM_SIZE => {
            c.size = point(lp);
            c.invalidate(hwnd, Changed::All);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = point(lp);
            let (x, y) = c.to_units(x, y);
            if msg == WM_LBUTTONDOWN { c.editor.mouse_down(x, y) } else { c.editor.double_click(x, y) }
            drop(c);
            unsafe {
                SetFocus(hwnd);
                SetCapture(hwnd);
            }
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lp);
            let (x, y) = c.to_units(x, y);
            c.editor.mouse_move(x, y, shift());
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut track) };
        }
        WM_LBUTTONUP => {
            c.editor.mouse_up();
            let asked = c.editor.has_request();
            drop(c);
            unsafe {
                ReleaseCapture();
                if asked {
                    PostMessageW(hwnd, WM_REQUEST, 0, 0);
                }
            }
        }
        // Another window took the mouse in the middle of a drag.
        WM_CAPTURECHANGED => c.editor.mouse_up(),
        WM_MOUSELEAVE => c.editor.mouse_leave(),
        WM_MOUSEWHEEL => {
            let (x, y) = point(lp);
            let mut p = windows_sys::Win32::Foundation::POINT { x, y };
            unsafe { ScreenToClient(hwnd, &mut p) };
            let (x, y) = c.to_units(p.x, p.y);
            let notches = (wp >> 16 & 0xffff) as i16 as f32 / 120.0;
            if !c.editor.wheel(x, y, notches, shift()) {
                return None;
            }
        }
        _ => return None,
    }
    Some(0)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = unsafe { &*(lp as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize) };
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<Content>;
    if !ptr.is_null() {
        if msg == WM_NCDESTROY {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Rc::from_raw(ptr));
            }
        } else {
            // Kept alive through the message even if handling it closes the window.
            let content = unsafe {
                Rc::increment_strong_count(ptr);
                Rc::from_raw(ptr)
            };
            // A panic must not unwind into the host.
            let done = catch_unwind(AssertUnwindSafe(|| handle(hwnd, msg, wp, lp, &content)));
            if let Ok(Some(result)) = done {
                return result;
            }
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}
