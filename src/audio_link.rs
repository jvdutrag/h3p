//! Whether the headset's classic Bluetooth (audio) link is connected to this computer.
//! The app only talks to the headset over BLE; audio is a separate link managed by the OS.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLink {
    Unknown,
    Connected,
    Disconnected,
}

/// `mac` is the classic Bluetooth address in the `AA:BB:CC:DD:EE:FF` form.
pub fn query(mac: &str) -> AudioLink {
    match platform::is_connected(mac) {
        Some(true) => AudioLink::Connected,
        Some(false) => AudioLink::Disconnected,
        None => AudioLink::Unknown,
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_foundation::NSString;
    use objc2_io_bluetooth::IOBluetoothDevice;

    pub fn is_connected(mac: &str) -> Option<bool> {
        let address = NSString::from_str(&mac.replace(':', "-"));
        let device = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&address)) }?;
        Some(unsafe { device.isConnected() })
    }
}

#[cfg(target_os = "linux")]
mod platform {
    pub fn is_connected(mac: &str) -> Option<bool> {
        let out = std::process::Command::new("bluetoothctl")
            .args(["info", mac])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() || text.contains("not available") {
            return Some(false);
        }
        super::parse_bluetoothctl(&text)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod platform {
    pub fn is_connected(_mac: &str) -> Option<bool> {
        None
    }
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_bluetoothctl(info: &str) -> Option<bool> {
    info.lines()
        .find_map(|l| l.trim().strip_prefix("Connected:"))
        .map(|v| v.trim() == "yes")
}

#[cfg(test)]
mod tests {
    use super::parse_bluetoothctl;

    #[test]
    fn reads_connected_flag() {
        let info = "Device AA:BB:CC:DD:EE:FF (public)\n\tName: QCY H3 Pro\n\tPaired: yes\n\tConnected: no\n";
        assert_eq!(parse_bluetoothctl(info), Some(false));
        assert_eq!(parse_bluetoothctl("\tConnected: yes\n"), Some(true));
        assert_eq!(parse_bluetoothctl("Device not available"), None);
    }
}
