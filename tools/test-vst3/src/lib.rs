//! Test plug-ins for Oxbeat's VST3 host, adapted from the gain example of the
//! `vst3` crate. Built plain it is "Oxbeat Test Gain", an effect that scales its
//! input by its Gain parameter. With `--features synth` it is "Oxbeat Test Synth",
//! an instrument that plays one sine voice per held note, scaled by Gain.
//! Gain is saved in the plug-in's state, so hosts can test saving and restoring.

#![allow(non_upper_case_globals, non_snake_case, unsafe_op_in_unsafe_fn)]

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_char, c_void};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{ptr, slice};

use vst3::{Class, ComRef, ComWrapper, Steinberg::Vst::*, Steinberg::*, uid};

const SYNTH: bool = cfg!(feature = "synth");

fn name() -> &'static str {
    if SYNTH { "Oxbeat Test Synth" } else { "Oxbeat Test Gain" }
}

fn copy_cstring(src: &str, dst: &mut [c_char]) {
    let c = CString::new(src).unwrap_or_default();
    let bytes = c.as_bytes_with_nul();
    for (s, d) in bytes.iter().zip(dst.iter_mut()) {
        *d = *s as c_char;
    }
    if bytes.len() > dst.len()
        && let Some(last) = dst.last_mut()
    {
        *last = 0;
    }
}

fn copy_wstring(src: &str, dst: &mut [TChar]) {
    let mut len = 0;
    for (s, d) in src.encode_utf16().zip(dst.iter_mut()) {
        *d = s as TChar;
        len += 1;
    }
    if len < dst.len() {
        dst[len] = 0;
    } else if let Some(last) = dst.last_mut() {
        *last = 0;
    }
}

unsafe fn read_gain(stream: *mut IBStream) -> Option<f64> {
    let stream = ComRef::from_raw(stream)?;
    let mut bytes = [0u8; 8];
    let mut read = 0;
    let r = stream.read(bytes.as_mut_ptr() as *mut c_void, 8, &mut read);
    (r == kResultOk && read == 8).then(|| f64::from_le_bytes(bytes).clamp(0.0, 1.0))
}

unsafe fn write_gain(stream: *mut IBStream, gain: f64) -> tresult {
    let Some(stream) = ComRef::from_raw(stream) else {
        return kInvalidArgument;
    };
    let mut bytes = gain.to_le_bytes();
    let mut written = 0;
    stream.write(bytes.as_mut_ptr() as *mut c_void, 8, &mut written)
}

struct Processor {
    gain: AtomicU64,
    rate: Cell<f64>,
    /// (pitch, phase) of held notes.
    voices: RefCell<[Option<(i16, f64)>; 16]>,
}

impl Class for Processor {
    type Interfaces = (IComponent, IAudioProcessor, IProcessContextRequirements);
}

impl Processor {
    const CID: TUID = if SYNTH {
        uid(0x0A7BEA71, 0x5E5741A1, 0x9A7E5713, 0x7E571001)
    } else {
        uid(0x0A7BEA71, 0x6A1A41A1, 0x9A7E5713, 0x7E571002)
    };

    fn new() -> Processor {
        Processor {
            gain: AtomicU64::new(0.5f64.to_bits()),
            rate: Cell::new(48_000.0),
            voices: RefCell::new([None; 16]),
        }
    }

    fn gain(&self) -> f64 {
        f64::from_bits(self.gain.load(Ordering::Relaxed))
    }
}

impl IPluginBaseTrait for Processor {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        kResultOk
    }
}

impl IComponentTrait for Processor {
    unsafe fn getControllerClassId(&self, class_id: *mut TUID) -> tresult {
        *class_id = Controller::CID;
        kResultOk
    }

    unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
        kResultOk
    }

    unsafe fn getBusCount(&self, media: MediaType, dir: BusDirection) -> i32 {
        match (media as MediaTypes, dir as BusDirections) {
            (MediaTypes_::kAudio, BusDirections_::kOutput) => 1,
            (MediaTypes_::kAudio, BusDirections_::kInput) => i32::from(!SYNTH),
            (MediaTypes_::kEvent, BusDirections_::kInput) => i32::from(SYNTH),
            _ => 0,
        }
    }

    unsafe fn getBusInfo(
        &self,
        media: MediaType,
        dir: BusDirection,
        index: i32,
        bus: *mut BusInfo,
    ) -> tresult {
        if index != 0 || self.getBusCount(media, dir) == 0 {
            return kInvalidArgument;
        }
        let bus = &mut *bus;
        bus.mediaType = media;
        bus.direction = dir;
        bus.busType = BusTypes_::kMain as BusType;
        bus.flags = BusInfo_::BusFlags_::kDefaultActive as u32;
        if media as MediaTypes == MediaTypes_::kEvent {
            bus.channelCount = 1;
            copy_wstring("MIDI In", &mut bus.name);
        } else {
            bus.channelCount = 2;
            let is_input = dir as BusDirections == BusDirections_::kInput;
            copy_wstring(if is_input { "Input" } else { "Output" }, &mut bus.name);
        }
        kResultOk
    }

    unsafe fn getRoutingInfo(&self, _i: *mut RoutingInfo, _o: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(&self, _m: MediaType, _d: BusDirection, _i: i32, _s: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setActive(&self, _state: TBool) -> tresult {
        *self.voices.borrow_mut() = [None; 16];
        kResultOk
    }

    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        match read_gain(state) {
            Some(g) => {
                self.gain.store(g.to_bits(), Ordering::Relaxed);
                kResultOk
            }
            None => kResultFalse,
        }
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        write_gain(state, self.gain())
    }
}

impl IAudioProcessorTrait for Processor {
    unsafe fn setBusArrangements(
        &self,
        inputs: *mut SpeakerArrangement,
        num_ins: i32,
        outputs: *mut SpeakerArrangement,
        num_outs: i32,
    ) -> tresult {
        let ins_ok = if SYNTH {
            num_ins == 0
        } else {
            num_ins == 1 && *inputs == SpeakerArr::kStereo
        };
        if ins_ok && num_outs == 1 && *outputs == SpeakerArr::kStereo {
            kResultTrue
        } else {
            kResultFalse
        }
    }

    unsafe fn getBusArrangement(
        &self,
        dir: BusDirection,
        index: i32,
        arr: *mut SpeakerArrangement,
    ) -> tresult {
        if index != 0 || self.getBusCount(MediaTypes_::kAudio as MediaType, dir) == 0 {
            return kInvalidArgument;
        }
        *arr = SpeakerArr::kStereo;
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if size as SymbolicSampleSizes == SymbolicSampleSizes_::kSample32 {
            kResultOk
        } else {
            kNotImplemented
        }
    }

    unsafe fn getLatencySamples(&self) -> u32 {
        0
    }

    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        if let Some(setup) = setup.as_ref() {
            self.rate.set(setup.sampleRate);
        }
        kResultOk
    }

    unsafe fn setProcessing(&self, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let data = &*data;

        if let Some(changes) = ComRef::from_raw(data.inputParameterChanges) {
            for i in 0..changes.getParameterCount() {
                if let Some(queue) = ComRef::from_raw(changes.getParameterData(i)) {
                    let points = queue.getPointCount();
                    let (mut offset, mut value) = (0, 0.0);
                    if queue.getParameterId() == 0
                        && points > 0
                        && queue.getPoint(points - 1, &mut offset, &mut value) == kResultTrue
                    {
                        self.gain.store(value.to_bits(), Ordering::Relaxed);
                    }
                }
            }
        }

        let n = data.numSamples as usize;
        if data.numOutputs < 1 || n == 0 {
            return kResultOk;
        }
        let gain = self.gain() as f32;
        let out_bus = &*data.outputs;
        if out_bus.numChannels != 2 {
            return kResultOk;
        }
        let outs = slice::from_raw_parts(out_bus.__field0.channelBuffers32, 2);
        let (out_l, out_r) = (
            slice::from_raw_parts_mut(outs[0], n),
            slice::from_raw_parts_mut(outs[1], n),
        );

        if !SYNTH {
            if data.numInputs < 1 || (*data.inputs).numChannels != 2 {
                return kResultOk;
            }
            let ins = slice::from_raw_parts((*data.inputs).__field0.channelBuffers32, 2);
            let (in_l, in_r) = (
                slice::from_raw_parts(ins[0], n),
                slice::from_raw_parts(ins[1], n),
            );
            for i in 0..n {
                out_l[i] = in_l[i] * gain;
                out_r[i] = in_r[i] * gain;
            }
            return kResultOk;
        }

        // Synth: events sorted by offset; render sample by sample.
        let events = ComRef::from_raw(data.inputEvents);
        let count = events.as_ref().map_or(0, |e| e.getEventCount());
        let mut next = 0;
        let mut voices = self.voices.borrow_mut();
        let rate = self.rate.get();
        for i in 0..n {
            while next < count {
                let mut e: Event = std::mem::zeroed();
                let Some(list) = &events else { break };
                if list.getEvent(next, &mut e) != kResultOk || e.sampleOffset as usize > i {
                    break;
                }
                next += 1;
                match e.r#type as u32 {
                    t if t == Event_::EventTypes_::kNoteOnEvent as u32 => {
                        let pitch = e.__field0.noteOn.pitch;
                        if let Some(v) = voices.iter_mut().find(|v| v.is_none()) {
                            *v = Some((pitch, 0.0));
                        }
                    }
                    t if t == Event_::EventTypes_::kNoteOffEvent as u32 => {
                        let pitch = e.__field0.noteOff.pitch;
                        for v in voices.iter_mut() {
                            if matches!(v, Some((p, _)) if *p == pitch) {
                                *v = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let mut s = 0.0;
            for (pitch, phase) in voices.iter_mut().flatten() {
                s += (*phase * std::f64::consts::TAU).sin() * 0.25;
                let freq = 440.0 * 2f64.powf((*pitch as f64 - 69.0) / 12.0);
                *phase = (*phase + freq / rate).fract();
            }
            out_l[i] = s as f32 * gain;
            out_r[i] = s as f32 * gain;
        }
        kResultOk
    }

    unsafe fn getTailSamples(&self) -> u32 {
        0
    }
}

impl IProcessContextRequirementsTrait for Processor {
    unsafe fn getProcessContextRequirements(&self) -> u32 {
        0
    }
}

struct Controller {
    gain: Cell<f64>,
}

impl Class for Controller {
    type Interfaces = (IEditController,);
}

impl Controller {
    const CID: TUID = if SYNTH {
        uid(0x0A7BEA71, 0x5E5741A1, 0x9A7E5713, 0x7E57C001)
    } else {
        uid(0x0A7BEA71, 0x6A1A41A1, 0x9A7E5713, 0x7E57C002)
    };
}

impl IPluginBaseTrait for Controller {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        kResultOk
    }
}

impl IEditControllerTrait for Controller {
    unsafe fn setComponentState(&self, state: *mut IBStream) -> tresult {
        if let Some(g) = read_gain(state) {
            self.gain.set(g);
        }
        kResultOk
    }
    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn getParameterCount(&self) -> i32 {
        1
    }
    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        if index != 0 {
            return kInvalidArgument;
        }
        let info = &mut *info;
        info.id = 0;
        copy_wstring("Gain", &mut info.title);
        copy_wstring("Gain", &mut info.shortTitle);
        copy_wstring("", &mut info.units);
        info.stepCount = 0;
        info.defaultNormalizedValue = 0.5;
        info.unitId = 0;
        info.flags = ParameterInfo_::ParameterFlags_::kCanAutomate as i32;
        kResultOk
    }
    unsafe fn getParamStringByValue(&self, id: u32, value: f64, string: *mut String128) -> tresult {
        if id != 0 {
            return kInvalidArgument;
        }
        copy_wstring(&format!("{:.0}%", value * 100.0), &mut *string);
        kResultOk
    }
    unsafe fn getParamValueByString(&self, _id: u32, _s: *mut TChar, _v: *mut f64) -> tresult {
        kNotImplemented
    }
    unsafe fn normalizedParamToPlain(&self, _id: u32, value: f64) -> f64 {
        value
    }
    unsafe fn plainParamToNormalized(&self, _id: u32, value: f64) -> f64 {
        value
    }
    unsafe fn getParamNormalized(&self, id: u32) -> f64 {
        if id == 0 { self.gain.get() } else { 0.0 }
    }
    unsafe fn setParamNormalized(&self, id: u32, value: f64) -> tresult {
        if id != 0 {
            return kInvalidArgument;
        }
        self.gain.set(value);
        kResultOk
    }
    unsafe fn setComponentHandler(&self, _handler: *mut IComponentHandler) -> tresult {
        kResultOk
    }
    unsafe fn createView(&self, _name: *const c_char) -> *mut IPlugView {
        ptr::null_mut()
    }
}

struct Factory;

impl Class for Factory {
    type Interfaces = (IPluginFactory2,);
}

impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        let info = &mut *info;
        copy_cstring("Oxbeat", &mut info.vendor);
        copy_cstring("", &mut info.url);
        copy_cstring("", &mut info.email);
        info.flags = PFactoryInfo_::FactoryFlags_::kUnicode as int32;
        kResultOk
    }

    unsafe fn countClasses(&self) -> i32 {
        2
    }

    unsafe fn getClassInfo(&self, index: i32, info: *mut PClassInfo) -> tresult {
        let info = &mut *info;
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as int32;
        copy_cstring(name(), &mut info.name);
        match index {
            0 => {
                info.cid = Processor::CID;
                copy_cstring("Audio Module Class", &mut info.category);
            }
            1 => {
                info.cid = Controller::CID;
                copy_cstring("Component Controller Class", &mut info.category);
            }
            _ => return kInvalidArgument,
        }
        kResultOk
    }

    unsafe fn createInstance(&self, cid: FIDString, iid: FIDString, obj: *mut *mut c_void) -> tresult {
        let instance = match *(cid as *const TUID) {
            Processor::CID => ComWrapper::new(Processor::new()).to_com_ptr::<FUnknown>(),
            Controller::CID => ComWrapper::new(Controller { gain: Cell::new(0.5) })
                .to_com_ptr::<FUnknown>(),
            _ => None,
        };
        match instance {
            Some(instance) => {
                let p = instance.as_ptr();
                ((*(*p).vtbl).queryInterface)(p, iid as *mut TUID, obj)
            }
            None => kInvalidArgument,
        }
    }
}

impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: i32, info: *mut PClassInfo2) -> tresult {
        let mut base: PClassInfo = std::mem::zeroed();
        let r = self.getClassInfo(index, &mut base);
        if r != kResultOk {
            return r;
        }
        let info = &mut *info;
        info.cid = base.cid;
        info.cardinality = base.cardinality;
        info.category = base.category;
        info.name = base.name;
        info.classFlags = 0;
        copy_cstring(if SYNTH { "Instrument|Synth" } else { "Fx|Tools" }, &mut info.subCategories);
        copy_cstring("Oxbeat", &mut info.vendor);
        copy_cstring("0.1.0", &mut info.version);
        copy_cstring("VST 3.7", &mut info.sdkVersion);
        kResultOk
    }
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
extern "system" fn ModuleEntry(_library_handle: *mut c_void) -> bool {
    true
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
extern "system" fn ModuleExit() -> bool {
    true
}

#[unsafe(no_mangle)]
extern "system" fn GetPluginFactory() -> *mut IPluginFactory {
    ComWrapper::new(Factory)
        .to_com_ptr::<IPluginFactory>()
        .map_or(ptr::null_mut(), |p| p.into_raw())
}
