//! What this computer calls itself and the addresses its interfaces hold. The
//! host serves on them and the downloads ask them whether a torrent client
//! runs here.

use std::net::IpAddr;

/// The machine's name, for `Hello::host`.
pub fn hostname() -> String {
    #[cfg(unix)]
    return rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned();
    #[cfg(not(unix))]
    return std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".to_string());
}

/// Every address on this machine's interfaces. A machine whose interfaces
/// cannot be listed has none to offer.
pub fn local_addresses() -> Vec<IpAddr> {
    local_interfaces().into_iter().map(|a| a.ip).collect()
}

/// One address on one of this machine's interfaces, with the interface's
/// name: `eth0` or `docker0` on Linux, `en0` or `utun3` on macOS, the
/// adapter's friendly name on Windows (`Ethernet`, `vEthernet (WSL)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalAddress {
    /// The interface's name; empty where the platform gives none.
    pub interface: String,
    pub ip: IpAddr,
}

/// Every address on this machine's interfaces, each with its interface's
/// name. A machine whose interfaces cannot be listed has none to offer.
pub fn local_interfaces() -> Vec<LocalAddress> {
    if_addrs::get_if_addrs()
        .map(|all| {
            all.into_iter()
                .map(|i| LocalAddress {
                    ip: i.ip(),
                    interface: i.name,
                })
                .collect()
        })
        .unwrap_or_default()
}
