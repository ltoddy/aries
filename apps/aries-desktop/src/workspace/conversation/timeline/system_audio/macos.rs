use std::ffi::CStr;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2_core_audio::{
    AudioDeviceCreateIOProcIDWithBlock, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID,
    AudioDeviceStart, AudioDeviceStop, AudioHardwareCreateAggregateDevice,
    AudioHardwareDestroyAggregateDevice, AudioObjectID, kAudioAggregateDeviceIsPrivateKey,
    kAudioAggregateDeviceNameKey, kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey,
    kAudioHardwareBadObjectError, kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey,
};
use objc2_core_audio_types::{AudioBufferList, AudioTimeStamp};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::NSUUID;

use self::analyzer::Analyzer;
use self::meter::Meter;
use self::tap::ProcessTap;
use crate::workspace::conversation::timeline::system_audio::{Spectrum, SystemAudioError};

mod analyzer;
mod meter;
mod tap;

const NAME: &str = "Aries Desktop Playback Meter";

fn check(status: i32) -> Result<(), SystemAudioError> {
    if status == 0 { Ok(()) } else { Err(SystemAudioError::start(status)) }
}

pub struct SystemAudio {
    device: AggregateDevice,
    proc_id: AudioDeviceIOProcID,
    meter: Arc<Meter>,
    analyzer: Analyzer,
}

impl SystemAudio {
    pub fn is_supported() -> bool {
        ProcessTap::is_supported()
    }

    pub fn start() -> Result<Self, SystemAudioError> {
        autoreleasepool(|_| Self::new())
    }

    fn new() -> Result<Self, SystemAudioError> {
        let device = AggregateDevice::new()?;
        let analyzer = Analyzer::new(device.tap.sample_rate()?);
        let meter = Arc::new(Meter::new(analyzer.len()));
        let callback_meter = Arc::clone(&meter);
        let callback = RcBlock::new(
            move |_: *const AudioTimeStamp,
                  input: *const AudioBufferList,
                  _: *const AudioTimeStamp,
                  _: *mut AudioBufferList,
                  _: *const AudioTimeStamp| {
                unsafe { callback_meter.sample(input) };
            },
        );
        let mut proc_id = None;
        check(unsafe {
            AudioDeviceCreateIOProcIDWithBlock(
                (&mut proc_id).into(),
                device.id,
                None,
                RcBlock::as_ptr(&callback).cast(),
            )
        })?;
        if proc_id.is_none() {
            return Err(SystemAudioError::start(kAudioHardwareBadObjectError));
        }
        let audio = Self { device, proc_id, meter, analyzer };
        check(unsafe { AudioDeviceStart(audio.device.id, audio.proc_id) })?;
        Ok(audio)
    }

    pub fn spectrum(&mut self) -> Spectrum {
        self.meter.spectrum(&mut self.analyzer)
    }
}

impl Drop for SystemAudio {
    fn drop(&mut self) {
        unsafe {
            AudioDeviceStop(self.device.id, self.proc_id);
            AudioDeviceDestroyIOProcID(self.device.id, self.proc_id);
        }
    }
}

#[derive(Debug)]
struct AggregateDevice {
    id: AudioObjectID,
    tap: ProcessTap,
}

impl AggregateDevice {
    fn new() -> Result<Self, SystemAudioError> {
        let (tap, tap_uid) = ProcessTap::new()?;
        let tap_uid: &CFString = tap_uid.as_ref();
        let enabled = CFBoolean::new(true);
        let sub_tap = CFDictionary::<CFString, CFType>::from_slices(
            &[&key(kAudioSubTapUIDKey), &key(kAudioSubTapDriftCompensationKey)],
            &[tap_uid, enabled],
        );
        let taps = CFArray::from_objects(&[&*sub_tap]);
        let uid = NSUUID::UUID().UUIDString();
        let uid: &CFString = uid.as_ref();
        let description = CFDictionary::<CFString, CFType>::from_slices(
            &[
                &key(kAudioAggregateDeviceNameKey),
                &key(kAudioAggregateDeviceUIDKey),
                &key(kAudioAggregateDeviceIsPrivateKey),
                &key(kAudioAggregateDeviceTapListKey),
            ],
            &[&CFString::from_static_str(NAME), uid, enabled, &taps],
        );
        let mut id = 0;
        check(unsafe {
            AudioHardwareCreateAggregateDevice(description.as_opaque(), (&mut id).into())
        })?;
        Ok(Self { id, tap })
    }
}

impl Drop for AggregateDevice {
    fn drop(&mut self) {
        unsafe { AudioHardwareDestroyAggregateDevice(self.id) };
    }
}

fn key(name: &CStr) -> CFRetained<CFString> {
    CFString::from_str(&name.to_string_lossy())
}
