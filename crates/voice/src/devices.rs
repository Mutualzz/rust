#[cfg(windows)]
mod system_default;

use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;

pub const DEFAULT_DEVICE_ID: &str = "default";
pub const COMMUNICATIONS_DEVICE_ID: &str = "communications";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub guid: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDevices {
    pub inputs: Vec<AudioDevice>,
    pub outputs: Vec<AudioDevice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultDevice {
    Default,
    Communications,
}

impl DefaultDevice {
    fn id(self) -> &'static str {
        match self {
            Self::Default => DEFAULT_DEVICE_ID,
            Self::Communications => COMMUNICATIONS_DEVICE_ID,
        }
    }

    fn label_prefix(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Communications => "Communications",
        }
    }

    fn from_id(device_id: &str) -> Option<Self> {
        match device_id {
            DEFAULT_DEVICE_ID => Some(Self::Default),
            COMMUNICATIONS_DEVICE_ID => Some(Self::Communications),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOption {
    pub id: String,
    pub label: String,
}

#[cfg(windows)]
fn system_default_guid(input: bool, default_device: DefaultDevice) -> Option<String> {
    system_default::default_endpoint_id(input, default_device)
}

#[cfg(not(windows))]
fn system_default_guid(_input: bool, _default_device: DefaultDevice) -> Option<String> {
    None
}

pub fn label_device_options(
    devices: &[AudioDevice],
    default_guid: Option<&str>,
    communications_guid: Option<&str>,
) -> Vec<DeviceOption> {
    let defaults = [
        (DefaultDevice::Default, default_guid),
        (DefaultDevice::Communications, communications_guid),
    ];
    let mut options: Vec<DeviceOption> = defaults
        .into_iter()
        .filter_map(|(default_device, guid)| {
            let device = devices
                .iter()
                .find(|device| Some(device.guid.as_str()) == guid)?;
            Some(DeviceOption {
                id: default_device.id().to_owned(),
                label: format!("{} - {}", default_device.label_prefix(), device.name),
            })
        })
        .collect();
    options.extend(devices.iter().map(|device| DeviceOption {
        id: device.guid.clone(),
        label: device.name.clone(),
    }));
    options
}

pub fn device_options(devices: &[AudioDevice], input: bool) -> Vec<DeviceOption> {
    label_device_options(
        devices,
        system_default_guid(input, DefaultDevice::Default).as_deref(),
        system_default_guid(input, DefaultDevice::Communications).as_deref(),
    )
}

pub fn select_input_device(factory: &PeerConnectionFactory, device_id: Option<&str>) {
    let Some(device_id) = device_id else {
        return;
    };
    if factory.set_recording_device_by_guid(device_id) {
        return;
    }
    if let Some(default_guid) = system_default_guid(true, DefaultDevice::Default) {
        factory.set_recording_device_by_guid(&default_guid);
    }
}

pub fn resolve_device_id(device_id: Option<&str>, input: bool) -> Option<String> {
    let device_id = device_id?;
    match DefaultDevice::from_id(device_id) {
        Some(default_device) => system_default_guid(input, default_device),
        None => Some(device_id.to_owned()),
    }
}

#[cfg(windows)]
pub use system_default::DeviceWatcher;

#[cfg(not(windows))]
pub struct DeviceWatcher;

#[cfg(not(windows))]
impl DeviceWatcher {
    pub fn new(_on_change: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        None
    }
}

pub struct PlatformAudio {
    factory: PeerConnectionFactory,
}

impl PlatformAudio {
    pub fn acquire(factory: &PeerConnectionFactory) -> Option<Self> {
        factory.acquire_platform_adm().then(|| Self {
            factory: factory.clone(),
        })
    }

    pub fn devices(&self) -> AudioDevices {
        let factory = &self.factory;
        let inputs = (0..factory.recording_devices().max(0) as u16)
            .map(|index| AudioDevice {
                name: factory.recording_device_name(index),
                guid: factory.recording_device_guid(index),
            })
            .collect();
        let outputs = (0..factory.playout_devices().max(0) as u16)
            .map(|index| AudioDevice {
                name: factory.playout_device_name(index),
                guid: factory.playout_device_guid(index),
            })
            .collect();
        AudioDevices { inputs, outputs }
    }
}

impl Drop for PlatformAudio {
    fn drop(&mut self) {
        self.factory.release_platform_adm();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, guid: &str) -> AudioDevice {
        AudioDevice {
            name: name.to_owned(),
            guid: guid.to_owned(),
        }
    }

    #[test]
    fn options_lead_with_default_and_communications_like_chromium() {
        let devices = [device("Speakers", "a"), device("Headset", "b")];
        let options = label_device_options(&devices, Some("a"), Some("b"));
        let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Default - Speakers",
                "Communications - Headset",
                "Speakers",
                "Headset"
            ]
        );
        assert_eq!(options[0].id, DEFAULT_DEVICE_ID);
        assert_eq!(options[1].id, COMMUNICATIONS_DEVICE_ID);
        assert_eq!(options[2].id, "a");

        let without_defaults = label_device_options(&devices, None, Some("missing"));
        assert_eq!(without_defaults.len(), 2);
    }

    #[test]
    fn concrete_ids_resolve_to_themselves() {
        assert_eq!(resolve_device_id(Some("a"), true).as_deref(), Some("a"));
        assert_eq!(resolve_device_id(None, true), None);
    }
}
