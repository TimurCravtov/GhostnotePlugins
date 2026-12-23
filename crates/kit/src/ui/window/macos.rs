//! On macOS the editor is an `NSView` that is put into the host's.
//!
//! Its class is made by hand instead of with `define_class!`: classes belong to the whole program,
//! and every Ghostnote plugin a host has loaded, or loaded before, brings its own code for one.

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{AnyThread, ClassType, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSDragOperation, NSEvent, NSEventModifierFlags, NSGraphicsContext, NSPasteboard, NSPasteboardTypeFileURL,
    NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_core_foundation::CFData;
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo,     kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSTimer, NSURL};
use vst3::Class;
use vst3::Steinberg::*;

use super::{Content, SMALLEST, SharedContent, answer, dialogs, install, scaled};
use crate::About;
use crate::edits::Edits;
use crate::ui::paint::Fonts;
use crate::ui::{Changed, Editor};

/// Seconds between two looks at what has changed.
const TICK: f64 = 1.0 / 60.0;
/// Points a trackpad scrolls for what a notch of a wheel does.
const NOTCH: f64 = 30.0;

/// Leaves the host at least half of its thread, however long drawing takes: unlike on Windows, the
/// timer isn't behind everything else in line.
#[derive(Default)]
pub struct Pace {
    /// When the next frame of an animation may be drawn.
    rest: Option<Instant>,
    /// One was left out.
    late: bool,
}

impl Pace {
    /// Whether to draw now, if something `moved`.
    fn go(&mut self, moved: bool) -> bool {
        let wanted = moved || self.late;
        self.late = wanted && self.rest.is_some_and(|r| Instant::now() < r);
        wanted && !self.late
    }

    fn drew(&mut self, since: Instant) {
        let now = Instant::now();
        self.rest = Some(now + (now - since));
        self.late = false;
    }
}

/// The `IPlugView` handed to the host.
pub struct EditorView {
    about: &'static About,
    content: SharedContent,
    open: RefCell<Option<Open>>,
    /// In points: macOS itself takes care of finer displays.
    size: Cell<(i32, i32)>,
}

struct Open {
    view: Retained<NSView>,
    timer: Retained<NSTimer>,
}

impl Class for EditorView {
    type Interfaces = (IPlugView,);
}

fn rect((w, h): (i32, i32)) -> NSRect {
    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w as f64, h as f64))
}

impl EditorView {
    pub fn new(about: &'static About, edits: Edits) -> Option<Self> {
        let editor = Editor::new(about, edits, Fonts::system(), about.folder().as_deref());
        let size = scaled(1.0);
        Some(Self { about, content: Content::new(editor, size), open: RefCell::new(None), size: Cell::new(size) })
    }

    fn close(&self) {
        let Some(Open { view, timer }) = self.open.take() else { return };
        // It holds on to the view until then.
        timer.invalidate();
        // Whatever still reaches the view does nothing without its content.
        drop(set_content(&view, None));
        view.removeFromSuperview();
    }
}

impl Drop for EditorView {
    fn drop(&mut self) {
        self.close();
    }
}

impl IPlugViewTrait for EditorView {
    unsafe fn isPlatformTypeSupported(&self, kind: FIDString) -> tresult {
        let view = !kind.is_null()
            && unsafe { std::ffi::CStr::from_ptr(kind) == std::ffi::CStr::from_ptr(kPlatformTypeNSView) };
        if view { kResultTrue } else { kResultFalse }
    }

    unsafe fn attached(&self, parent: *mut c_void, kind: FIDString) -> tresult {
        let supported = unsafe { self.isPlatformTypeSupported(kind) } == kResultTrue;
        if !supported || MainThreadMarker::new().is_none() || self.open.borrow().is_some() {
            return kResultFalse;
        }
        // SAFETY: the host promises an NSView.
        let Some(parent) = (unsafe { (parent as *const NSView).as_ref() }) else { return kResultFalse };
        let Some(class) = class(self.about) else { return kResultFalse };
        // SAFETY: the class is one of views, with the initializer it has from them.
        let view: Retained<NSView> = unsafe {
            let new: Allocated<NSView> = msg_send![class, alloc];
            msg_send![new, initWithFrame: rect(self.size.get())]
        };
        set_content(&view, Some(Rc::clone(&self.content)));
        let options = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view has the methods that these two call.
        let timer = unsafe {
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, options, Some(&view), None);
            view.addTrackingArea(&area);
            view.registerForDraggedTypes(&NSArray::from_slice(&[NSPasteboardTypeFileURL]));
            let timer = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(TICK, &view, sel!(ghostnoteTick:), None, true);
            // Also while a menu is open or the window is being resized.
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        };
        parent.addSubview(&view);
        *self.open.borrow_mut() = Some(Open { view, timer });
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
        self.size.set((r.right - r.left, r.bottom - r.top));
        if let Some(open) = &*self.open.borrow() {
            open.view.setFrameSize(rect(self.size.get()).size);
            open.view.setNeedsDisplay(true);
        }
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

// ---- the class of the view ----

const CONTENT: &std::ffi::CStr = c"ghostnoteContent";

/// This plugin's own class of views, registered when the first window opens. It is never taken back:
/// macOS may hold on to a view a little longer than its window.
fn class(about: &About) -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        // Another copy of this plugin may have been here before, even at the same address.
        let mut class = (0..1000).find_map(|n| {
            let name = CString::new(format!("Ghostnote{}View{:x}n{n}", about.short, &raw const CLASS as usize)).ok()?;
            ClassBuilder::new(&name, NSView::class())
        })?;
        class.add_ivar::<*const c_void>(CONTENT);
        type Event = *mut AnyObject;
        // SAFETY: these are the types that AppKit declares for these methods.
        unsafe {
            class.add_method(sel!(isFlipped), yes as extern "C-unwind" fn(_, _) -> _);
            class.add_method(sel!(isOpaque), yes as extern "C-unwind" fn(_, _) -> _);
            class.add_method(sel!(mouseDownCanMoveWindow), no as extern "C-unwind" fn(_, _) -> _);
            class.add_method(sel!(acceptsFirstMouse:), first_mouse as extern "C-unwind" fn(_, _, Event) -> _);
            class.add_method(sel!(drawRect:), draw as extern "C-unwind" fn(_, _, NSRect));
            class.add_method(sel!(viewDidChangeBackingProperties), display_changed as extern "C-unwind" fn(_, _));
            class.add_method(sel!(mouseDown:), mouse_down as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(mouseDragged:), mouse_moved as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(mouseMoved:), mouse_moved as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(mouseUp:), mouse_up as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(mouseEntered:), mouse_moved as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(mouseExited:), mouse_exited as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(scrollWheel:), wheel as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(draggingEntered:), dragging as extern "C-unwind" fn(_, _, Event) -> _);
            class.add_method(sel!(performDragOperation:), dropped as extern "C-unwind" fn(_, _, Event) -> _);
            class.add_method(sel!(ghostnoteTick:), tick as extern "C-unwind" fn(_, _, Event));
            class.add_method(sel!(ghostnoteAnswer), answer_request as extern "C-unwind" fn(_, _));
        }
        Some(class.register())
    })
}

/// Where a view keeps its content: a pointer from `Rc::into_raw`, or null.
fn slot(view: &NSView) -> *mut *const RefCell<Content> {
    let view: &AnyObject = view;
    let ivar = view.class().instance_variable(CONTENT).expect("made with it");
    // SAFETY: only views of `class` get here, and all pointers are alike.
    unsafe { ivar.load_ptr::<*const c_void>(view) }.cast()
}

/// Gives the view its content and returns what it had.
fn set_content(view: &NSView, content: Option<SharedContent>) -> Option<SharedContent> {
    let new = content.map_or(std::ptr::null(), Rc::into_raw);
    // SAFETY: the slot owns what it points to.
    unsafe {
        let old = slot(view).replace(new);
        (!old.is_null()).then(|| Rc::from_raw(old))
    }
}

/// Runs `f` with the view's content, which stays alive even if that closes the window. A panic must
/// not unwind into the host.
fn with<T>(view: &NSView, f: impl FnOnce(&SharedContent) -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: as above; the view keeps its own reference.
        let content = unsafe {
            let ptr = slot(view).read();
            if ptr.is_null() {
                return None;
            }
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };
        Some(f(&content))
    }))
    .ok()
    .flatten()
}

/// Runs `f` with the content, unless it is in use: telling the host about a change can bring the
/// next event before the first is done.
fn edit<T>(view: &NSView, f: impl FnOnce(&mut Content) -> T) -> Option<T> {
    with(view, |content| {
        let mut c = content.try_borrow_mut().ok()?;
        let (NSSize { width, height }, scale) = (view.bounds().size, pixels_per_point(view));
        c.size = ((width * scale).round() as i32, (height * scale).round() as i32);
        Some(f(&mut c))
    })
    .flatten()
}

fn pixels_per_point(view: &NSView) -> f64 {
    view.window().map_or(1.0, |w| w.backingScaleFactor())
}

/// Where the mouse is, in the editor's units.
fn place(view: &NSView, event: &NSEvent, c: &Content) -> (f32, f32) {
    let p = view.convertPoint_fromView(event.locationInWindow(), None);
    let scale = pixels_per_point(view);
    c.to_units((p.x * scale).floor() as i32, (p.y * scale).floor() as i32)
}

/// Runs `f` with the content and an event of the mouse.
fn mouse<T>(view: &NSView, event: *mut AnyObject, f: impl FnOnce(&mut Content, &NSEvent, f32, f32) -> T) -> Option<T> {
    // SAFETY: AppKit calls the methods for the mouse with an event.
    let event = unsafe { event.cast::<NSEvent>().as_ref() }?;
    edit(view, |c| {
        let (x, y) = place(view, event, c);
        f(c, event, x, y)
    })
}

fn shift(event: &NSEvent) -> bool {
    event.modifierFlags().contains(NSEventModifierFlags::Shift)
}

extern "C-unwind" fn yes(_: &NSView, _: Sel) -> Bool {
    Bool::YES
}

extern "C-unwind" fn no(_: &NSView, _: Sel) -> Bool {
    Bool::NO
}

/// A click that brings the window to the front already turns the knob under it.
extern "C-unwind" fn first_mouse(_: &NSView, _: Sel, _event: *mut AnyObject) -> Bool {
    Bool::YES
}

extern "C-unwind" fn display_changed(view: &NSView, _: Sel) {
    view.setNeedsDisplay(true);
}

extern "C-unwind" fn draw(view: &NSView, _: Sel, _dirty: NSRect) {
    edit(view, |c| {
        let Some(context) = NSGraphicsContext::currentContext() else { return };
        let started = Instant::now();
        if !c.compose() {
            return;
        }
        let (mut rects, mut count) = (std::ptr::null(), 0);
        // SAFETY: both are filled in, and the list lives as long as this drawing.
        let rects: &[NSRect] = unsafe {
            view.getRectsBeingDrawn_count(&mut rects, &mut count);
            if rects.is_null() { &[] } else { std::slice::from_raw_parts(rects, count as usize) }
        };
        for r in rects {
            show(&context.CGContext(), c, pixels_per_point(view), r);
        }
        c.pace.drew(started);
    });
}

/// Copies the pixels of one part of the view, given in points, to the screen.
fn show(context: &CGContext, c: &Content, scale: f64, r: &NSRect) {
    let (w, h) = (c.size.0 as f64, c.size.1 as f64);
    let (left, top) = ((r.origin.x * scale).floor().clamp(0.0, w), (r.origin.y * scale).floor().clamp(0.0, h));
    let right = ((r.origin.x + r.size.width) * scale).ceil().clamp(left, w);
    let bottom = ((r.origin.y + r.size.height) * scale).ceil().clamp(top, h);
    let (columns, rows) = ((right - left) as usize, (bottom - top) as usize);
    if columns == 0 || rows == 0 {
        return;
    }
    // A copy, because macOS may read it after this returns.
    let mut bytes = Vec::with_capacity(columns * rows * 4);
    for row in c.pixels.chunks_exact(c.size.0 as usize).skip(top as usize).take(rows) {
        bytes.extend(row[left as usize..][..columns].iter().flat_map(|p| p.to_le_bytes()));
    }
    let data = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(&bytes)));
    let format = CGBitmapInfo(CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::NoneSkipFirst.0);
    // SAFETY: the data has `rows` rows of `columns` pixels of 32 bits.
    let image = unsafe {
        let colors = CGColorSpace::with_name(Some(kCGColorSpaceSRGB));
        let intent = CGColorRenderingIntent::RenderingIntentDefault;
        CGImage::new(columns, rows, 8, 32, columns * 4, colors.as_deref(), format, data.as_deref(), std::ptr::null(), false, intent)
    };
    let size = NSSize::new(columns as f64 / scale, rows as f64 / scale);
    CGContext::save_g_state(Some(context));
    // Images have their first row at the top, which is at the bottom in a view counted from the top.
    CGContext::translate_ctm(Some(context), left / scale, top / scale + size.height);
    CGContext::scale_ctm(Some(context), 1.0, -1.0);
    CGContext::draw_image(Some(context), NSRect::new(NSPoint::ZERO, size), image.as_deref());
    CGContext::restore_g_state(Some(context));
}

extern "C-unwind" fn tick(view: &NSView, _: Sel, _timer: *mut AnyObject) {
    edit(view, |c| {
        let changed = c.editor.tick();
        if changed == Changed::All {
            view.setNeedsDisplay(true);
        } else if c.pace.go(changed == Changed::Motion) {
            let scale = pixels_per_point(view);
            for b in c.moving() {
                let [left, top, right, bottom] = b.map(|v| v as f64 / scale);
                view.setNeedsDisplayInRect(NSRect::new(NSPoint::new(left, top), NSSize::new(right - left, bottom - top)));
            }
        }
    });
}

extern "C-unwind" fn mouse_down(view: &NSView, _: Sel, event: *mut AnyObject) {
    mouse(view, event, |c, event, x, y| {
        // The third click of a fast row is a first one again.
        if event.clickCount() > 0 && event.clickCount() % 2 == 0 { c.editor.double_click(x, y) } else { c.editor.mouse_down(x, y) }
    });
}

extern "C-unwind" fn mouse_moved(view: &NSView, _: Sel, event: *mut AnyObject) {
    mouse(view, event, |c, event, x, y| c.editor.mouse_move(x, y, shift(event)));
}

extern "C-unwind" fn mouse_up(view: &NSView, _: Sel, event: *mut AnyObject) {
    let asked = mouse(view, event, |c, _, _, _| {
        c.editor.mouse_up();
        c.editor.has_request()
    });
    if asked == Some(true) {
        // After this event: a dialog would keep it from ending.
        // SAFETY: the view has this method, without arguments.
        unsafe {
            let none: Option<&AnyObject> = None;
            let _: () = msg_send![view, performSelector: sel!(ghostnoteAnswer), withObject: none, afterDelay: 0.0f64];
        }
    }
}

extern "C-unwind" fn mouse_exited(view: &NSView, _: Sel, _event: *mut AnyObject) {
    edit(view, |c| c.editor.mouse_leave());
}

extern "C-unwind" fn wheel(view: &NSView, _: Sel, event: *mut AnyObject) {
    let used = mouse(view, event, |c, event, x, y| {
        // With Shift macOS turns the wheel sideways.
        let turned = if event.scrollingDeltaY() != 0.0 { event.scrollingDeltaY() } else if shift(event) { event.scrollingDeltaX() } else { 0.0 };
        let notches = if event.hasPreciseScrollingDeltas() { turned / NOTCH } else { turned.clamp(-3.0, 3.0) };
        notches == 0.0 || c.editor.wheel(x, y, notches as f32, shift(event))
    });
    if used == Some(false) {
        // SAFETY: what any view does with a wheel it has no use for.
        unsafe {
            let next: Option<Retained<AnyObject>> = msg_send![view, nextResponder];
            if let Some(next) = next {
                let _: () = msg_send![&next, scrollWheel: event];
            }
        }
    }
}

extern "C-unwind" fn answer_request(view: &NSView, _: Sel) {
    if let Some(main) = MainThreadMarker::new() {
        with(view, |content| answer(main, content));
    }
}

extern "C-unwind" fn dragging(_: &NSView, _: Sel, _info: *mut AnyObject) -> NSDragOperation {
    NSDragOperation::Copy
}

extern "C-unwind" fn dropped(view: &NSView, _: Sel, info: *mut AnyObject) -> Bool {
    let done = with(view, |content| {
        // SAFETY: AppKit calls this with what is being dragged, and URLs is what is asked for.
        let files: Vec<_> = unsafe {
            let board: Retained<NSPasteboard> = msg_send![info, draggingPasteboard];
            let urls = board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None);
            urls.iter().flat_map(|urls| urls.iter()).filter_map(|u| dialogs::path(&*u.downcast::<NSURL>().ok()?)).collect()
        };
        install(content, &files);
        !files.is_empty()
    });
    Bool::new(done == Some(true))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_frame_that_was_left_out_is_drawn_later() {
        let mut pace = Pace::default();
        assert!(!pace.go(false));
        assert!(pace.go(true));
        pace.drew(Instant::now() - Duration::from_millis(40));
        assert!(!pace.go(true), "right after a slow one");
        std::thread::sleep(Duration::from_millis(60));
        assert!(pace.go(false), "nothing moves any more, but the last frame is missing");
        assert!(!pace.go(false));
    }
}
