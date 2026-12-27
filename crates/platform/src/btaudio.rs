//! Connect or disconnect a paired Bluetooth audio device through its Windows audio driver.
use crate::util::take;
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::System::Com::*;

/// Names of paired Bluetooth audio devices that can be connected or disconnected.
pub fn names() -> Vec<String> {
    let mut out = vec![];
    for (name, _) in controls() {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Whether an audio endpoint name matches a Bluetooth device name.
pub fn same(endpoint: &str, device: &str) -> bool {
    let e = endpoint.trim().to_lowercase();
    let d = device.trim().to_lowercase();
    !e.is_empty() && !d.is_empty() && (e == d || (e.starts_with(&d) && e[d.len()..].starts_with(' ')))
}

/// Ask Windows to connect (`on = true`) or disconnect (`on = false`) a Bluetooth audio device.
/// Returns true when at least one matching endpoint accepted the request.
pub fn connect(device: &str, on: bool) -> bool {
    let prop = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: if on { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT }.0 as u32, Flags: KSPROPERTY_TYPE_GET },
        },
    };
    let mut ok = false;
    for (name, ks) in controls() {
        if !same(&name, device) {
            continue;
        }
        let mut returned = 0u32;
        if unsafe { ks.KsProperty(&prop, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut returned) }.is_ok() {
            ok = true;
        }
    }
    ok
}

fn controls() -> Vec<(String, IKsControl)> {
    let mut out = vec![];
    unsafe {
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
        let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0 | DEVICE_STATE_NOTPRESENT.0);
        let Ok(list) = e.EnumAudioEndpoints(eAll, states) else { return out };
        let Ok(count) = list.GetCount() else { return out };
        for i in 0..count {
            let Ok(d) = list.Item(i) else { continue };
            if let Ok(Some(item)) = control(&e, &d) {
                out.push(item);
            }
        }
    }
    out
}

fn control(e: &IMMDeviceEnumerator, d: &IMMDevice) -> Result<Option<(String, IKsControl)>> {
    unsafe {
        let topo: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
        let conn = topo.GetConnector(0)?;
        let part: IPart = conn.GetConnectedTo()?.cast()?;
        let id = take(part.GetTopologyObject()?.GetDeviceId()?);
        if !id.to_ascii_lowercase().contains("bth") {
            return Ok(None);
        }
        let p = d.OpenPropertyStore(STGM_READ)?;
        let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
        let friendly = p.GetValue(&key)?.to_string();
        let wid = HSTRING::from(&id);
        let ks: IKsControl = e.GetDevice(PCWSTR(wid.as_ptr()))?.Activate(CLSCTX_ALL, None)?;
        Ok(Some((device_name(&friendly).to_string(), ks)))
    }
}

/// Text inside the outermost last pair of brackets, or the whole string when there are none.
fn device_name(friendly: &str) -> &str {
    let s = friendly.trim();
    let Some(end) = s.rfind(')') else { return s };
    let mut depth = 0usize;
    for (i, ch) in s[..=end].char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return s[i + 1..end].trim();
                }
            }
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_reading() {
        assert_eq!(device_name("Headphones (WH-1000XM4)"), "WH-1000XM4");
        assert_eq!(device_name("Headset (AirPods (2nd gen))"), "AirPods (2nd gen)");
        assert_eq!(device_name("Headphones (1) (WH-1000XM4)"), "WH-1000XM4");
        assert_eq!(device_name("WH-1000XM4"), "WH-1000XM4");
        assert_eq!(device_name("Device (unclosed"), "Device (unclosed");
        assert_eq!(device_name("Device unopened)"), "Device unopened)");
    }

    #[test]
    fn matching_names() {
        assert!(same("WH-1000XM4", "WH-1000XM4"));
        assert!(same("  wh-1000xm4 ", "WH-1000XM4"));
        assert!(same("WH-1000XM4 Stereo", "WH-1000XM4"));
        assert!(same("WH-1000XM4 Hands-Free AG Audio", "WH-1000XM4"));
        assert!(!same("WH-1000XM40", "WH-1000XM4"));
        assert!(!same("WH-1000XM4", "WH-1000XM4 Stereo"));
        assert!(!same("", "WH-1000XM4"));
        assert!(!same("WH-1000XM4", ""));
    }
}
