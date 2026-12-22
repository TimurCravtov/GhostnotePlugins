//! The VST3 side: one object that is both the processor and the controller.

use std::cell::UnsafeCell;
use std::ffi::{c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComRef, ComWrapper, uid};

use crate::edits::HandlerSlot;
use crate::params::{MOD_WHEEL, PITCH_BEND, PRESET, SUSTAIN_PEDAL};
use crate::shared::Shared;
use crate::{About, Controllers, Engine, Event as NoteEvent, Note, Time};

const VENDOR: &str = "Ghostnote";
const URL: &str = "https://github.com/TimurCravtov/GhostnotePlugins";

const MIDI_PARAMS: [(u32, &str, f64); 3] =
    [(PITCH_BEND, "Pitch Bend", 0.5), (MOD_WHEEL, "Mod Wheel", 0.0), (SUSTAIN_PEDAL, "Sustain Pedal", 0.0)];
const MAX_EVENTS: usize = 512;
const STATE_VERSION: u32 = 1;

fn copy_ascii(src: &str, dst: &mut [c_char]) {
    dst.fill(0);
    let room = dst.len() - 1;
    for (d, s) in dst[..room].iter_mut().zip(src.bytes()) {
        *d = s as c_char;
    }
}

fn copy_wide(src: &str, dst: &mut [TChar]) {
    dst.fill(0);
    let room = dst.len() - 1;
    for (d, s) in dst[..room].iter_mut().zip(src.encode_utf16()) {
        *d = s as TChar;
    }
}

struct Audio {
    sample_rate: f32,
    engine: Option<Box<dyn Engine>>,
    events: Vec<NoteEvent>,
    view: Vec<f32>,
}

struct Component {
    about: &'static About,
    shared: Arc<Shared>,
    handler: Arc<HandlerSlot>,
    /// Touched by `setActive`/`setupProcessing` and `process`, which hosts never overlap.
    audio: UnsafeCell<Audio>,
}

impl Class for Component {
    type Interfaces = (IComponent, IAudioProcessor, IEditController, IMidiMapping, IProcessContextRequirements);
}

impl Component {
    fn new(about: &'static About) -> Self {
        about.sounds();
        Self {
            about,
            shared: Arc::new(Shared::new(about.params, about.view)),
            handler: Arc::default(),
            audio: UnsafeCell::new(Audio {
                sample_rate: 44_100.0,
                engine: None,
                events: Vec::with_capacity(MAX_EVENTS),
                view: vec![0.0; about.view],
            }),
        }
    }

    /// 0 when the settings are the player's own, else 1 + the position among the built-in presets.
    fn preset_index(&self, norm: f64) -> usize {
        (norm.clamp(0.0, 1.0) * self.about.sounds().len() as f64).round() as usize
    }

    /// Returns false for ids this plugin doesn't have.
    fn set_param(&self, id: u32, v: f64) -> bool {
        let v = v as f32;
        match id {
            PITCH_BEND => self.shared.bend.set(v),
            MOD_WHEEL => self.shared.wheel.set(v),
            SUSTAIN_PEDAL => self.shared.pedal.store(v >= 0.5, std::sync::atomic::Ordering::Relaxed),
            PRESET => {
                if let Some(p) = self.preset_index(v as f64).checked_sub(1) {
                    self.about.sounds()[p].apply(&self.shared.values);
                }
            }
            id if (id as usize) < self.count() => self.shared.values.set(id as usize, v),
            _ => return false,
        }
        true
    }

    fn count(&self) -> usize {
        self.about.params.len()
    }

    fn controllers(&self) -> Controllers {
        Controllers {
            bend: (self.shared.bend.get() - 0.5) * 4.0,
            wheel: self.shared.wheel.get(),
            pedal: self.shared.pedal.load(std::sync::atomic::Ordering::Relaxed),
        }
    }

    /// `magic, version, count, (id, value)...`, little-endian. Ids that a later version adds are
    /// simply missing from an older state and get their defaults.
    fn save(&self) -> Vec<u8> {
        let mut out = self.about.magic.to_vec();
        out.extend(STATE_VERSION.to_le_bytes());
        out.extend((self.count() as u32).to_le_bytes());
        for i in 0..self.count() {
            out.extend((i as u32).to_le_bytes());
            out.extend(self.shared.values.get(i).to_le_bytes());
        }
        out
    }

    fn restore(&self, data: &[u8]) -> bool {
        let Some(rest) = data.strip_prefix(self.about.magic) else { return false };
        let word = |i: usize| rest.get(i * 4..i * 4 + 4).map(|b| [b[0], b[1], b[2], b[3]]);
        let Some(count) = word(1).map(u32::from_le_bytes) else { return false };
        for (i, p) in self.about.params.iter().enumerate() {
            self.shared.values.set(i, p.default_normalized());
        }
        for k in 0..count as usize {
            let (Some(id), Some(v)) = (word(2 + k * 2), word(3 + k * 2)) else { break };
            let id = u32::from_le_bytes(id) as usize;
            if id < self.count() {
                self.shared.values.set(id, f32::from_le_bytes(v));
            }
        }
        true
    }

    unsafe fn read_state(&self, stream: *mut IBStream) -> tresult {
        let Some(s) = (unsafe { ComRef::from_raw(stream) }) else { return kInvalidArgument };
        let mut data = Vec::new();
        let mut buf = [0u8; 1024];
        while data.len() < 1 << 20 {
            let mut got = 0;
            let res = unsafe { s.read(buf.as_mut_ptr() as *mut c_void, buf.len() as i32, &mut got) };
            if res != kResultOk || got <= 0 {
                break;
            }
            data.extend_from_slice(&buf[..got as usize]);
        }
        if self.restore(&data) { kResultOk } else { kResultFalse }
    }

    unsafe fn write_state(&self, stream: *mut IBStream) -> tresult {
        let Some(s) = (unsafe { ComRef::from_raw(stream) }) else { return kInvalidArgument };
        let mut data = self.save();
        let mut done = 0;
        while done < data.len() {
            let rest = &mut data[done..];
            let mut wrote = 0;
            let res = unsafe { s.write(rest.as_mut_ptr() as *mut c_void, rest.len() as i32, &mut wrote) };
            if res != kResultOk || wrote <= 0 {
                return kResultFalse;
            }
            done += wrote as usize;
        }
        kResultOk
    }

    /// SAFETY: `data` must be a valid `ProcessData` whose buffers hold `numSamples` samples.
    unsafe fn run(&self, data: &ProcessData) {
        if let Some(changes) = unsafe { ComRef::from_raw(data.inputParameterChanges) } {
            // A preset goes first, so that parameters sent along with it change the preset.
            for presets in [true, false] {
                for i in 0..unsafe { changes.getParameterCount() } {
                    let Some(q) = (unsafe { ComRef::from_raw(changes.getParameterData(i)) }) else { continue };
                    let id = unsafe { q.getParameterId() };
                    if (id == PRESET) != presets {
                        continue;
                    }
                    let (mut offset, mut value) = (0, 0.0);
                    let last = unsafe { q.getPointCount() } - 1;
                    if last >= 0 && unsafe { q.getPoint(last, &mut offset, &mut value) } == kResultOk {
                        self.set_param(id, value);
                    }
                }
            }
        }

        let frames = data.numSamples.max(0) as usize;
        if frames == 0 || data.numOutputs < 1 || data.outputs.is_null() {
            return;
        }
        let bus = unsafe { &mut *data.outputs };
        let buffers = unsafe { bus.__field0.channelBuffers32 };
        if bus.numChannels < 2 || buffers.is_null() {
            return;
        }
        let (left, right) = unsafe { (*buffers, *buffers.add(1)) };
        if left.is_null() || right.is_null() {
            return;
        }
        let (l, r) = unsafe { (std::slice::from_raw_parts_mut(left, frames), std::slice::from_raw_parts_mut(right, frames)) };
        bus.silenceFlags = 0;

        // SAFETY: see `audio`.
        let audio = unsafe { &mut *self.audio.get() };
        let Some(engine) = &mut audio.engine else {
            l.fill(0.0);
            r.fill(0.0);
            return;
        };
        let events = &mut audio.events;
        events.clear();
        while events.len() < MAX_EVENTS / 4 {
            let Some(note) = self.shared.from_window.pop() else { break };
            events.push(NoteEvent { at: 0, note });
        }
        if let Some(list) = unsafe { ComRef::from_raw(data.inputEvents) } {
            for i in 0..unsafe { list.getEventCount() } {
                if events.len() == MAX_EVENTS {
                    break;
                }
                let mut e: Event = unsafe { std::mem::zeroed() };
                if unsafe { list.getEvent(i, &mut e) } != kResultOk {
                    continue;
                }
                let note = match e.r#type as u32 {
                    t if t == Event_::EventTypes_::kNoteOnEvent as u32 => {
                        let on = unsafe { e.__field0.noteOn };
                        let note = on.pitch.clamp(0, 127) as u8;
                        if on.velocity > 0.0 { Note::On { note, velocity: on.velocity } } else { Note::Off { note } }
                    }
                    t if t == Event_::EventTypes_::kNoteOffEvent as u32 => {
                        Note::Off { note: unsafe { e.__field0.noteOff }.pitch.clamp(0, 127) as u8 }
                    }
                    _ => continue,
                };
                events.push(NoteEvent { at: (e.sampleOffset.max(0) as usize).min(frames - 1), note });
            }
        }
        events.sort_unstable_by_key(|e| e.at);

        let has = |c: &ProcessContext, flag| c.state & flag as u32 != 0;
        let context = unsafe { data.processContext.as_ref() };
        let time = Time {
            tempo: context.filter(|c| has(c, ProcessContext_::StatesAndFlags_::kTempoValid)).map_or(120.0, |c| c.tempo as f32),
            beat: context
                .filter(|c| has(c, ProcessContext_::StatesAndFlags_::kPlaying) && has(c, ProcessContext_::StatesAndFlags_::kProjectTimeMusicValid))
                .map(|c| c.projectTimeMusic),
        };
        engine.process(&self.shared.values, self.controllers(), time, events, l, r);

        engine.view(&mut audio.view);
        self.shared.show(&audio.view);
        for (m, buf) in self.shared.meter.iter().zip([&*l, &*r]) {
            let peak = buf.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            let fall = (-(frames as f32) / (0.25 * audio.sample_rate)).exp();
            m.set(peak.max(m.get() * fall));
        }
    }
}

impl IPluginBaseTrait for Component {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        self.handler.set(None);
        kResultOk
    }
}

impl IComponentTrait for Component {
    unsafe fn getControllerClassId(&self, _class_id: *mut TUID) -> tresult {
        // This object is its own controller.
        kResultFalse
    }

    unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
        kResultOk
    }

    unsafe fn getBusCount(&self, media: MediaType, dir: BusDirection) -> int32 {
        let audio_out = media == MediaTypes_::kAudio as MediaType && dir == BusDirections_::kOutput as BusDirection;
        let notes_in = media == MediaTypes_::kEvent as MediaType && dir == BusDirections_::kInput as BusDirection;
        (audio_out || notes_in) as int32
    }

    unsafe fn getBusInfo(&self, media: MediaType, dir: BusDirection, index: int32, bus: *mut BusInfo) -> tresult {
        if index != 0 || bus.is_null() || unsafe { self.getBusCount(media, dir) } == 0 {
            return kInvalidArgument;
        }
        let bus = unsafe { &mut *bus };
        let audio = media == MediaTypes_::kAudio as MediaType;
        bus.mediaType = media;
        bus.direction = dir;
        bus.channelCount = if audio { 2 } else { 1 };
        copy_wide(if audio { "Output" } else { "Notes" }, &mut bus.name);
        bus.busType = BusTypes_::kMain as BusType;
        bus.flags = BusInfo_::BusFlags_::kDefaultActive as uint32;
        kResultOk
    }

    unsafe fn getRoutingInfo(&self, _in: *mut RoutingInfo, _out: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(&self, media: MediaType, dir: BusDirection, index: int32, _state: TBool) -> tresult {
        if index == 0 && unsafe { self.getBusCount(media, dir) } == 1 { kResultOk } else { kInvalidArgument }
    }

    unsafe fn setActive(&self, state: TBool) -> tresult {
        // SAFETY: see `audio`.
        let audio = unsafe { &mut *self.audio.get() };
        // Built here so that `process` never allocates.
        audio.engine = (state != 0).then(|| (self.about.engine)(audio.sample_rate));
        audio.view.fill(0.0);
        self.shared.show(&audio.view);
        kResultOk
    }

    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        unsafe { self.read_state(state) }
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        unsafe { self.write_state(state) }
    }
}

impl IAudioProcessorTrait for Component {
    unsafe fn setBusArrangements(
        &self,
        _inputs: *mut SpeakerArrangement,
        num_ins: int32,
        outputs: *mut SpeakerArrangement,
        num_outs: int32,
    ) -> tresult {
        let stereo = num_ins == 0 && num_outs == 1 && unsafe { outputs.as_ref() } == Some(&SpeakerArr::kStereo);
        if stereo { kResultTrue } else { kResultFalse }
    }

    unsafe fn getBusArrangement(&self, dir: BusDirection, index: int32, arr: *mut SpeakerArrangement) -> tresult {
        if dir != BusDirections_::kOutput as BusDirection || index != 0 || arr.is_null() {
            return kInvalidArgument;
        }
        unsafe { *arr = SpeakerArr::kStereo };
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: int32) -> tresult {
        if size == SymbolicSampleSizes_::kSample32 as int32 { kResultOk } else { kResultFalse }
    }

    unsafe fn getLatencySamples(&self) -> uint32 {
        0
    }

    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        let Some(setup) = (unsafe { setup.as_ref() }) else { return kInvalidArgument };
        if setup.symbolicSampleSize != SymbolicSampleSizes_::kSample32 as int32 {
            return kResultFalse;
        }
        // SAFETY: see `audio`.
        unsafe { &mut *self.audio.get() }.sample_rate = setup.sampleRate as f32;
        kResultOk
    }

    unsafe fn setProcessing(&self, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let Some(data) = (unsafe { data.as_ref() }) else { return kInvalidArgument };
        // A panic must not unwind into (and take down) the host.
        match catch_unwind(AssertUnwindSafe(|| unsafe { self.run(data) })) {
            Ok(()) => kResultOk,
            Err(_) => kInternalError,
        }
    }

    unsafe fn getTailSamples(&self) -> uint32 {
        // SAFETY: see `audio`.
        (unsafe { &*self.audio.get() }.sample_rate * 8.0) as uint32
    }
}

impl IProcessContextRequirementsTrait for Component {
    unsafe fn getProcessContextRequirements(&self) -> uint32 {
        IProcessContextRequirements_::Flags_::kNeedTempo as uint32
            | IProcessContextRequirements_::Flags_::kNeedProjectTimeMusic as uint32
            | IProcessContextRequirements_::Flags_::kNeedTransportState as uint32
    }
}

impl IMidiMappingTrait for Component {
    unsafe fn getMidiControllerAssignment(
        &self,
        bus: int32,
        _channel: int16,
        controller: CtrlNumber,
        id: *mut ParamID,
    ) -> tresult {
        if bus != 0 || id.is_null() {
            return kResultFalse;
        }
        let found = match controller as u32 {
            c if c == ControllerNumbers_::kPitchBend as u32 => PITCH_BEND,
            c if c == ControllerNumbers_::kCtrlModWheel as u32 => MOD_WHEEL,
            c if c == ControllerNumbers_::kCtrlSustainOnOff as u32 => SUSTAIN_PEDAL,
            _ => return kResultFalse,
        };
        unsafe { *id = found };
        kResultTrue
    }
}

impl IEditControllerTrait for Component {
    unsafe fn setComponentState(&self, state: *mut IBStream) -> tresult {
        unsafe { self.read_state(state) }
    }

    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        // Everything is in the component's state.
        kResultOk
    }

    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getParameterCount(&self) -> int32 {
        (self.count() + MIDI_PARAMS.len() + 1) as int32
    }

    unsafe fn getParameterInfo(&self, index: int32, info: *mut ParameterInfo) -> tresult {
        if info.is_null() || index < 0 {
            return kInvalidArgument;
        }
        let info = unsafe { &mut *info };
        *info = unsafe { std::mem::zeroed() };
        let index = index as usize;
        info.unitId = kRootUnitId;
        if let Some(p) = self.about.params.get(index) {
            info.id = index as u32;
            copy_wide(p.name, &mut info.title);
            copy_wide(p.label, &mut info.shortTitle);
            copy_wide(p.unit, &mut info.units);
            info.stepCount = p.steps();
            info.defaultNormalizedValue = p.default_normalized() as f64;
            info.flags = ParameterInfo_::ParameterFlags_::kCanAutomate as int32;
            if p.steps() > 0 {
                info.flags |= ParameterInfo_::ParameterFlags_::kIsList as int32;
            }
            kResultOk
        } else if let Some((id, name, default)) = MIDI_PARAMS.get(index - self.count()) {
            info.id = *id;
            copy_wide(name, &mut info.title);
            copy_wide(name, &mut info.shortTitle);
            info.defaultNormalizedValue = *default;
            info.flags = ParameterInfo_::ParameterFlags_::kIsHidden as int32;
            kResultOk
        } else if index == self.count() + MIDI_PARAMS.len() {
            info.id = PRESET;
            copy_wide("Preset", &mut info.title);
            copy_wide("Preset", &mut info.shortTitle);
            info.stepCount = self.about.sounds().len() as int32;
            info.flags = (ParameterInfo_::ParameterFlags_::kIsProgramChange | ParameterInfo_::ParameterFlags_::kIsList) as int32;
            kResultOk
        } else {
            kInvalidArgument
        }
    }

    unsafe fn getParamStringByValue(&self, id: ParamID, value: ParamValue, string: *mut String128) -> tresult {
        if string.is_null() {
            return kInvalidArgument;
        }
        let text = match self.about.params.get(id as usize) {
            Some(p) => p.number(value as f32),
            None if id == PRESET => {
                self.preset_index(value).checked_sub(1).map_or("Custom", |i| &self.about.sounds()[i].name).to_string()
            }
            None => format!("{value:.2}"),
        };
        copy_wide(&text, unsafe { &mut *string });
        kResultOk
    }

    unsafe fn getParamValueByString(&self, id: ParamID, string: *mut TChar, value: *mut ParamValue) -> tresult {
        let Some(p) = self.about.params.get(id as usize) else { return kInvalidArgument };
        if string.is_null() || value.is_null() {
            return kInvalidArgument;
        }
        let len = (0..128).take_while(|&i| unsafe { *string.add(i) } != 0).count();
        let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(string as *const u16, len) });
        match p.parse(&text) {
            Some(v) => {
                unsafe { *value = v as f64 };
                kResultOk
            }
            None => kResultFalse,
        }
    }

    unsafe fn normalizedParamToPlain(&self, id: ParamID, value: ParamValue) -> ParamValue {
        self.about.params.get(id as usize).map_or(value, |p| p.plain(value as f32) as f64)
    }

    unsafe fn plainParamToNormalized(&self, id: ParamID, plain: ParamValue) -> ParamValue {
        self.about.params.get(id as usize).map_or(plain, |p| p.normalized(plain as f32) as f64)
    }

    unsafe fn getParamNormalized(&self, id: ParamID) -> ParamValue {
        match id {
            PRESET => {
                let sounds = self.about.sounds();
                let now = sounds.iter().position(|p| p.matches(&self.shared.values)).map_or(0, |i| i + 1);
                now as f64 / sounds.len() as f64
            }
            PITCH_BEND => self.shared.bend.get() as f64,
            MOD_WHEEL => self.shared.wheel.get() as f64,
            SUSTAIN_PEDAL => self.shared.pedal.load(std::sync::atomic::Ordering::Relaxed) as u8 as f64,
            id if (id as usize) < self.count() => self.shared.values.get(id as usize) as f64,
            _ => 0.0,
        }
    }

    unsafe fn setParamNormalized(&self, id: ParamID, value: ParamValue) -> tresult {
        if !self.set_param(id, value) {
            return kInvalidArgument;
        }
        if id == PRESET {
            if let Some(h) = self.handler.get() {
                unsafe { h.restartComponent(RestartFlags_::kParamValuesChanged as int32) };
            }
        }
        kResultOk
    }

    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        self.handler.set(unsafe { ComRef::from_raw(handler) }.map(|h| h.to_com_ptr()));
        kResultOk
    }

    unsafe fn createView(&self, name: FIDString) -> *mut IPlugView {
        let wanted = !name.is_null() && unsafe { std::ffi::CStr::from_ptr(name) }.to_bytes() == b"editor";
        #[cfg(windows)]
        if wanted {
            let edits = crate::edits::Edits { shared: Arc::clone(&self.shared), handler: Arc::clone(&self.handler) };
            if let Some(view) = crate::ui::window::EditorView::new(self.about, edits) {
                if let Some(ptr) = ComWrapper::new(view).to_com_ptr::<IPlugView>() {
                    return ptr.into_raw();
                }
            }
        }
        // Elsewhere hosts show their own list of parameters.
        let _ = wanted;
        std::ptr::null_mut()
    }
}

struct Factory(&'static About);

impl Factory {
    fn class_id(&self) -> TUID {
        let [a, b, c, d] = self.0.class_id;
        uid(a, b, c, d)
    }
}

impl Class for Factory {
    type Interfaces = (IPluginFactory2,);
}

impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        let Some(info) = (unsafe { info.as_mut() }) else { return kInvalidArgument };
        copy_ascii(VENDOR, &mut info.vendor);
        copy_ascii(URL, &mut info.url);
        copy_ascii("", &mut info.email);
        info.flags = PFactoryInfo_::FactoryFlags_::kUnicode as int32;
        kResultOk
    }

    unsafe fn countClasses(&self) -> int32 {
        1
    }

    unsafe fn getClassInfo(&self, index: int32, info: *mut PClassInfo) -> tresult {
        let Some(info) = (unsafe { info.as_mut() }).filter(|_| index == 0) else { return kInvalidArgument };
        info.cid = self.class_id();
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as int32;
        copy_ascii("Audio Module Class", &mut info.category);
        copy_ascii(self.0.name, &mut info.name);
        kResultOk
    }

    unsafe fn createInstance(&self, cid: FIDString, iid: FIDString, obj: *mut *mut c_void) -> tresult {
        if cid.is_null() || iid.is_null() || obj.is_null() {
            return kInvalidArgument;
        }
        unsafe { *obj = std::ptr::null_mut() };
        if unsafe { *(cid as *const TUID) } != self.class_id() {
            return kInvalidArgument;
        }
        let Some(unknown) = ComWrapper::new(Component::new(self.0)).to_com_ptr::<FUnknown>() else { return kInternalError };
        let ptr = unknown.as_ptr();
        // The host's reference is the one this adds; ours goes away with `unknown`.
        unsafe { ((*(*ptr).vtbl).queryInterface)(ptr, iid as *mut TUID, obj) }
    }
}

impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: int32, info: *mut PClassInfo2) -> tresult {
        let Some(info) = (unsafe { info.as_mut() }).filter(|_| index == 0) else { return kInvalidArgument };
        info.cid = self.class_id();
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as int32;
        copy_ascii("Audio Module Class", &mut info.category);
        copy_ascii(self.0.name, &mut info.name);
        info.classFlags = 0;
        copy_ascii("Instrument|Synth", &mut info.subCategories);
        copy_ascii(VENDOR, &mut info.vendor);
        copy_ascii(self.0.version, &mut info.version);
        copy_ascii("VST 3.7", &mut info.sdkVersion);
        kResultOk
    }
}

pub fn factory(about: &'static About) -> *mut c_void {
    ComWrapper::new(Factory(about)).to_com_ptr::<IPluginFactory>().map_or(std::ptr::null_mut(), |f| f.into_raw() as *mut c_void)
}

/// Exports the functions a host calls to load the plugin described by a `static` [`About`].
#[macro_export]
macro_rules! vst3 {
    ($about:path) => {
        #[cfg(target_os = "windows")]
        #[unsafe(no_mangle)]
        extern "system" fn InitDll() -> bool {
            true
        }

        #[cfg(target_os = "windows")]
        #[unsafe(no_mangle)]
        extern "system" fn ExitDll() -> bool {
            $crate::ui::window::unregister(&$about);
            true
        }

        #[cfg(target_os = "macos")]
        #[unsafe(no_mangle)]
        extern "system" fn bundleEntry(_bundle: *mut std::ffi::c_void) -> bool {
            true
        }

        #[cfg(target_os = "macos")]
        #[unsafe(no_mangle)]
        extern "system" fn bundleExit() -> bool {
            true
        }

        #[cfg(target_os = "linux")]
        #[unsafe(no_mangle)]
        extern "system" fn ModuleEntry(_library: *mut std::ffi::c_void) -> bool {
            true
        }

        #[cfg(target_os = "linux")]
        #[unsafe(no_mangle)]
        extern "system" fn ModuleExit() -> bool {
            true
        }

        #[cfg(not(target_family = "wasm"))]
        #[unsafe(no_mangle)]
        extern "system" fn GetPluginFactory() -> *mut std::ffi::c_void {
            $crate::plugin::factory(&$about)
        }
    };
}
