use std::ffi::c_void;
use std::sync::Arc;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_NOTIFY_ACTION, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL,
    CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER,
    CM_NOTIFY_FILTER_0, CM_NOTIFY_FILTER_0_0, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
    CM_Register_Notification, CM_Unregister_Notification, CR_SUCCESS, HCMNOTIFICATION,
};
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{GUID, PCWSTR, Result, implement};

use super::DefaultDevice;

const VIDEO_CAMERA_INTERFACE: GUID = GUID::from_u128(0xe5323777_f976_4f5b_9b55_b94699c46e44);

type ChangeCallback = Arc<dyn Fn() + Send + Sync>;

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
    on_change: ChangeCallback,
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

unsafe extern "system" fn camera_notification(
    _notification: HCMNOTIFICATION,
    context: *const c_void,
    action: CM_NOTIFY_ACTION,
    _event_data: *const CM_NOTIFY_EVENT_DATA,
    _event_data_size: u32,
) -> u32 {
    if action == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL
        || action == CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL
    {
        let on_change = unsafe { &*(context as *const ChangeCallback) };
        on_change();
    }
    0
}

struct CameraNotifications {
    handle: HCMNOTIFICATION,
    context: *mut ChangeCallback,
}

impl CameraNotifications {
    fn register(on_change: ChangeCallback) -> Option<Self> {
        let context = Box::into_raw(Box::new(on_change));
        let filter = CM_NOTIFY_FILTER {
            cbSize: size_of::<CM_NOTIFY_FILTER>() as u32,
            FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            u: CM_NOTIFY_FILTER_0 {
                DeviceInterface: CM_NOTIFY_FILTER_0_0 {
                    ClassGuid: VIDEO_CAMERA_INTERFACE,
                },
            },
            ..CM_NOTIFY_FILTER::default()
        };
        let mut handle = HCMNOTIFICATION(std::ptr::null_mut());
        let result = unsafe {
            CM_Register_Notification(
                &filter,
                Some(context as *const c_void),
                Some(camera_notification),
                &mut handle,
            )
        };
        if result != CR_SUCCESS {
            drop(unsafe { Box::from_raw(context) });
            return None;
        }
        Some(Self { handle, context })
    }
}

impl Drop for CameraNotifications {
    fn drop(&mut self) {
        unsafe {
            let _ = CM_Unregister_Notification(self.handle);
            drop(Box::from_raw(self.context));
        }
    }
}

pub struct DeviceWatcher {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
    _cameras: Option<CameraNotifications>,
}

impl DeviceWatcher {
    pub fn new(on_change: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let on_change: ChangeCallback = Arc::new(on_change);
        let enumerator = enumerator()?;
        let client: IMMNotificationClient = DeviceNotifications {
            on_change: on_change.clone(),
        }
        .into();
        unsafe {
            enumerator
                .RegisterEndpointNotificationCallback(&client)
                .ok()?
        };
        Some(Self {
            enumerator,
            client,
            _cameras: CameraNotifications::register(on_change),
        })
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
