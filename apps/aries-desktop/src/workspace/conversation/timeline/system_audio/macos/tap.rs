use std::ptr::{self, NonNull};
use std::sync::LazyLock;

use libloading::os::unix::Library;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::{available, msg_send};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, CATapDescription,
    CATapMuteBehavior, kAudioDeviceUnsupportedFormatError, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsBigEndian, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved, kAudioFormatFlagsNativeEndian, kAudioFormatLinearPCM,
};
use objc2_foundation::{NSArray, NSString};

use crate::workspace::conversation::timeline::system_audio::SystemAudioError;
use crate::workspace::conversation::timeline::system_audio::macos::{NAME, check};

type CreateTap = unsafe extern "C-unwind" fn(Option<&CATapDescription>, *mut AudioObjectID) -> i32;
type DestroyTap = unsafe extern "C-unwind" fn(AudioObjectID) -> i32;

static API: LazyLock<Option<TapApi>> = LazyLock::new(TapApi::load);

struct TapApi {
    class: &'static AnyClass,
    create: CreateTap,
    destroy: DestroyTap,
}

impl TapApi {
    fn load() -> Option<Self> {
        if !available!(macos = 14.2) {
            return None;
        }
        let class = AnyClass::get(c"CATapDescription")?;
        let library = Library::this();
        unsafe {
            let create = *library.get::<CreateTap>(b"AudioHardwareCreateProcessTap\0").ok()?;
            let destroy = *library.get::<DestroyTap>(b"AudioHardwareDestroyProcessTap\0").ok()?;
            Some(Self { class, create, destroy })
        }
    }
}

#[derive(Debug)]
pub struct ProcessTap {
    id: AudioObjectID,
    destroy: DestroyTap,
}

impl ProcessTap {
    pub fn is_supported() -> bool {
        API.is_some()
    }

    pub fn new() -> Result<(Self, Retained<NSString>), SystemAudioError> {
        let api = API.as_ref().ok_or_else(SystemAudioError::unsupported)?;
        let excluded = NSArray::new();
        let description = unsafe {
            CATapDescription::initStereoGlobalTapButExcludeProcesses(
                msg_send![api.class, alloc],
                &excluded,
            )
        };
        let mut id = 0;
        unsafe {
            description.setName(&NSString::from_str(NAME));
            description.setPrivate(true);
            description.setMuteBehavior(CATapMuteBehavior::Unmuted);
            check((api.create)(Some(&description), &mut id))?;
        }
        let tap = Self { id, destroy: api.destroy };
        let uid = unsafe { description.UUID() }.UUIDString();
        Ok((tap, uid))
    }

    pub fn sample_rate(&self) -> Result<f32, SystemAudioError> {
        let address = Self::format_address();
        let mut format: AudioStreamBasicDescription = unsafe { std::mem::zeroed() };
        let mut size = size_of_val(&format) as u32;
        check(unsafe {
            AudioObjectGetPropertyData(
                self.id,
                (&address).into(),
                0,
                ptr::null(),
                (&mut size).into(),
                NonNull::from(&mut format).cast(),
            )
        })?;

        let flags = format.mFormatFlags;
        let channels = if flags & kAudioFormatFlagIsNonInterleaved != 0 {
            1
        } else {
            format.mChannelsPerFrame
        };
        if size as usize != size_of_val(&format)
            || format.mFormatID != kAudioFormatLinearPCM
            || flags & kAudioFormatFlagIsFloat == 0
            || flags & kAudioFormatFlagIsBigEndian != kAudioFormatFlagsNativeEndian
            || format.mBitsPerChannel != 32
            || !(1..=2).contains(&format.mChannelsPerFrame)
            || !(1000.0..=768000.0).contains(&format.mSampleRate)
            || channels.checked_mul(size_of::<f32>() as u32) != Some(format.mBytesPerFrame)
        {
            return Err(SystemAudioError::start(kAudioDeviceUnsupportedFormatError));
        }
        Ok(format.mSampleRate as f32)
    }

    fn format_address() -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress {
            mSelector: kAudioTapPropertyFormat,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        }
    }
}

impl Drop for ProcessTap {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.id) };
    }
}
