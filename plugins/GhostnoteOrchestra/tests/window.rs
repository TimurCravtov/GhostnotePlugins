//! Opens the plugin's window on macOS and uses it with real events. Does nothing elsewhere.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use ghostnote_kit::Note;
    use ghostnote_kit::edits::Edits;
    use ghostnote_kit::shared::Shared;
    use ghostnote_kit::ui::paint::Fonts;
    use ghostnote_kit::ui::window::EditorView;
    use ghostnote_kit::ui::{Editor, HEIGHT, WIDTH};
    use ghostnote_orchestra::ABOUT;
    use ghostnote_orchestra::params::P;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
    use objc2_app_kit::*;
    use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};
    use vst3::Steinberg::*;

    struct Window {
        window: Retained<NSWindow>,
        view: EditorView,
        shared: Arc<Shared>,
    }

    fn app() -> Retained<NSApplication> {
        NSApplication::sharedApplication(MainThreadMarker::new().expect("the main thread"))
    }

    /// The system's event loop, as a host runs it.
    fn wait(milliseconds: u64) {
        let end = Instant::now() + Duration::from_millis(milliseconds);
        while Instant::now() < end {
            autoreleasepool(|_| {
                let soon = NSDate::dateWithTimeIntervalSinceNow(0.005);
                let mode = unsafe { NSDefaultRunLoopMode };
                if let Some(e) = app().nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&soon), mode, true) {
                    app().sendEvent(&e);
                }
            });
        }
    }

    fn edits(shared: &Arc<Shared>) -> Edits {
        Edits { shared: Arc::clone(shared), handler: Arc::default() }
    }

    impl Window {
        fn open() -> Self {
            let mtm = MainThreadMarker::new().expect("the main thread");
            let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
            let view = EditorView::new(&ABOUT, edits(&shared)).expect("a view");
            let frame = NSRect::new(NSPoint::new(80.0, 80.0), NSSize::new(WIDTH as f64, HEIGHT as f64));
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    frame,
                    NSWindowStyleMask::Titled,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { window.setReleasedWhenClosed(false) };
            let w = Self { window, view, shared };
            assert_eq!(w.attach(), kResultOk);
            assert_eq!(w.attach(), kResultFalse, "it is open already");
            w.window.makeKeyAndOrderFront(None);
            wait(300);
            w
        }

        fn attach(&self) -> tresult {
            let parent = self.window.contentView().expect("a content view");
            unsafe { self.view.attached(Retained::as_ptr(&parent) as *mut c_void, kPlatformTypeNSView) }
        }

        fn own(&self) -> Retained<NSView> {
            self.window.contentView().expect("a content view").subviews().firstObject().expect("the plugin's view")
        }

        /// Sends an event of the mouse at a point of the editor.
        fn mouse(&self, kind: NSEventType, x: f32, y: f32, clicks: isize) {
            let at = NSPoint::new(x as f64, (HEIGHT - y) as f64);
            let none = NSEventModifierFlags::empty();
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, at, none, 0.0, self.window.windowNumber(), None, 0, clicks, 1.0,
            );
            self.window.sendEvent(&event.expect("an event"));
        }

        fn click(&self, x: f32, y: f32) {
            self.mouse(NSEventType::LeftMouseDown, x, y, 1);
            self.mouse(NSEventType::LeftMouseUp, x, y, 1);
        }

        /// How many colors a picture of the view has, up to a few.
        fn colors(&self) -> usize {
            let view = self.own();
            let all = view.bounds();
            let picture = view.bitmapImageRepForCachingDisplayInRect(all).expect("a picture");
            view.cacheDisplayInRect_toBitmapImageRep(all, &picture);
            let len = (picture.bytesPerRow() * picture.pixelsHigh()) as usize;
            let bytes = unsafe { std::slice::from_raw_parts(picture.bitmapData(), len) };
            let mut seen = std::collections::HashSet::new();
            bytes.chunks_exact(4).step_by(7).for_each(|p| {
                seen.insert([p[0], p[1], p[2]]);
            });
            seen.len()
        }
    }

    /// The middle of a knob.
    fn knob(id: usize) -> (f32, f32) {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        let editor = Editor::new(&ABOUT, edits(&shared), Fonts::embedded(), None);
        let [x, y, w, _] = editor.controls().iter().find(|c| c.id == id).expect("a control").area;
        (x + w * 0.5, y + 47.0)
    }

    pub fn main() {
        // The dialogs start in the presets folder, and make it. Not in the real one.
        let home = std::env::temp_dir().join(format!("ghostnote-window-{}", std::process::id()));
        std::fs::create_dir_all(&home).expect("a folder");
        // SAFETY: nothing else runs yet.
        unsafe { std::env::set_var("HOME", &home) };
        app().setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app().finishLaunching();

        let w = Window::open();
        println!("draws: {} colors", w.colors());
        assert!(w.colors() > 500);

        println!("turns a knob");
        let value = |w: &Window| w.shared.values.get(P::Volume as usize);
        let (x, y) = knob(P::Volume as usize);
        let before = value(&w);
        w.mouse(NSEventType::LeftMouseDown, x, y, 1);
        w.mouse(NSEventType::LeftMouseDragged, x, y + 38.0, 1);
        w.mouse(NSEventType::LeftMouseUp, x, y + 38.0, 1);
        assert!((value(&w) - (before - 0.2)).abs() < 0.02, "{before} became {}", value(&w));

        println!("scrolls it");
        let turned = value(&w);
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, 1, 0, 0).expect("an event");
        // An event without a window says where it is on the screen; the view takes that for its window.
        let screen = NSScreen::screens(MainThreadMarker::new().expect("the main thread")).firstObject().expect("a screen").frame();
        CGEvent::set_location(Some(&event), NSPoint::new(x as f64, screen.size.height - (HEIGHT - y) as f64));
        w.own().scrollWheel(&NSEvent::eventWithCGEvent(&event).expect("an event"));
        assert!(value(&w) > turned, "{turned} stayed");

        println!("puts it back");
        w.click(x, y);
        w.mouse(NSEventType::LeftMouseDown, x, y, 2);
        w.mouse(NSEventType::LeftMouseUp, x, y, 2);
        assert!((value(&w) - before).abs() < 1e-4);

        println!("plays a key");
        w.mouse(NSEventType::LeftMouseDown, 612.0, 390.0, 1);
        let Some(Note::On { note, .. }) = w.shared.from_window.pop() else { panic!("no note") };
        w.mouse(NSEventType::LeftMouseUp, 612.0, 390.0, 1);
        assert!(matches!(w.shared.from_window.pop(), Some(Note::Off { note: n }) if n == note));

        println!("animates");
        let mut view = vec![0.0; ABOUT.view];
        view[67] = 1.0;
        w.shared.show(&view);
        wait(400);
        // An animation leaves the host time for its own work.
        let (start, mut busy) = (Instant::now(), Duration::ZERO);
        while start.elapsed() < Duration::from_millis(600) {
            let step = Instant::now();
            wait(1);
            busy += step.elapsed().saturating_sub(Duration::from_millis(6));
            w.shared.meter[0].set(start.elapsed().as_secs_f32());
        }
        println!("  busy for {:.0}% of the time", busy.as_secs_f32() / start.elapsed().as_secs_f32() * 100.0);
        let (start, mut frames) = (Instant::now(), 0);
        while start.elapsed() < Duration::from_millis(500) {
            w.own().display();
            frames += 1;
        }
        println!("  {:.1} ms for a whole frame", 500.0 / frames as f32);

        println!("opens the dialogs and lets them go");
        w.click(WIDTH * 0.5, 24.0);
        wait(100);
        for (name, x) in [("Install", 902.0), ("Save sound", 810.0)] {
            w.click(x, 66.0);
            // SAFETY: the app has this method; it ends the dialog that is open by then.
            unsafe {
                let none: Option<&AnyObject> = None;
                let modes = objc2_foundation::NSArray::from_slice(&[NSModalPanelRunLoopMode]);
                let _: () = msg_send![&app(), performSelector: sel!(abortModal), withObject: none, afterDelay: 1.5f64, inModes: &*modes];
            }
            // The dialog runs a loop of its own, so this takes as long as it is open.
            let started = Instant::now();
            wait(200);
            assert!(started.elapsed() > Duration::from_millis(1000), "no dialog for {name}");
        }
        assert!(home.join("Documents/Ghostnote/Presets").is_dir(), "the folder they start in was not made");
        w.click(20.0, 600.0);

        println!("grows");
        let mut size = ViewRect { left: 0, top: 0, right: 100, bottom: 100 };
        unsafe {
            assert_eq!(w.view.checkSizeConstraint(&mut size), kResultTrue);
            assert!(size.right > 500 && size.bottom > 300);
            size = ViewRect { left: 0, top: 0, right: 1300, bottom: 700 };
            assert_eq!(w.view.onSize(&mut size), kResultOk);
        }
        assert_eq!(w.own().frame().size, NSSize::new(1300.0, 700.0));
        assert!(w.colors() > 500);

        println!("closes and opens again beside another");
        let other = Window::open();
        let old = w.own();
        assert_eq!(unsafe { w.view.removed() }, kResultOk);
        assert!(w.window.contentView().expect("a content view").subviews().is_empty());
        // Whoever still has the old view gets no answer from it, and no crash.
        old.display();
        let event = NSEvent::eventWithCGEvent(&event).expect("an event");
        old.mouseUp(&event);
        old.mouseMoved(&event);
        drop(old);
        wait(100);
        assert!(other.colors() > 500);
        assert_eq!(w.attach(), kResultOk);
        wait(200);
        assert!(w.colors() > 500);
        // Without `removed`, as some hosts do it.
        drop(w);
        drop(other);
        wait(100);
        let _ = std::fs::remove_dir_all(&home);
        println!("ok");
    }
}
