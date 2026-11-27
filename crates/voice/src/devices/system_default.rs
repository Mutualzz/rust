use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{PCWSTR, Result, implement};

use super::DefaultDevice;

fn enumerator() -> Option<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

fn flow(input: bool) -> EDataFlow {
    if input { eCapture } else { eRender }
}

fn role(default_device: DefaultDevice) -> ERole {
    match default_device {
        DefaultDevice::Default => eConsole,
        DefaultDevice::Communications => eCommunications,
    }
}

pub fn default_endpoint_id(input: bool, default_device: DefaultDevice) -> Option<String> {
    let enumerator = enumerator()?;
    unsafe {
        let device = enumerator
            .GetDefaultAudioEndpoint(flow(input), role(default_device))
            .ok()?;
        let endpoint_id = device.GetId().ok()?;
        let text = endpoint_id.to_string().ok();
        CoTaskMemFree(Some(endpoint_id.0 as *const core::ffi::c_void));
        text
    }
}

#[implement(IMMNotificationClient)]
struct DeviceNotifications {
    on_change: Box<dyn Fn() + Send + Sync>,
}

impl IMMNotificationClient_Impl for DeviceNotifications_Impl {
    fn OnDeviceStateChanged(&self, _device_id: &PCWSTR, _new_state: DEVICE_STATE) -> Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDeviceAdded(&self, _device_id: &PCWSTR) -> Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDeviceRemoved(&self, _device_id: &PCWSTR) -> Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        _role: ERole,
        _default_device_id: &PCWSTR,
    ) -> Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _device_id: &PCWSTR,
        _key: &windows::Win32::Foundation::PROPERTYKEY,
    ) -> Result<()> {
        Ok(())
    }
}

pub struct DeviceWatcher {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl DeviceWatcher {
    pub fn new(on_change: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let enumerator = enumerator()?;
        let client: IMMNotificationClient = DeviceNotifications {
            on_change: Box::new(on_change),
        }
        .into();
        unsafe {
            enumerator
                .RegisterEndpointNotificationCallback(&client)
                .ok()?
        };
        Some(Self { enumerator, client })
    }
}

impl Drop for DeviceWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.client);
        }
    }
}
