use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Iface {
    pub name: String,
    pub index: u32,
    pub addr: Ipv4Addr,
    pub mask: Ipv4Addr,
}

impl Iface {
    pub fn holds(&self, peer: Ipv4Addr) -> bool {
        let m = u32::from(self.mask);
        u32::from(peer) & m == u32::from(self.addr) & m
    }
}

fn private(a: Ipv4Addr) -> bool {
    a.is_private() || a.is_link_local()
}

pub fn pick(all: &[Iface]) -> Option<Iface> {
    let usable = |i: &&Iface| i.name.starts_with("en") && private(i.addr);
    all.iter()
        .filter(usable)
        .find(|i| i.name == "en0")
        .or_else(|| all.iter().filter(usable).min_by_key(|i| i.name.clone()))
        .cloned()
}

#[cfg(unix)]
pub fn interfaces() -> Vec<Iface> {
    use std::ffi::CStr;
    let mut out = Vec::new();
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut cur = head;
        while !cur.is_null() {
            let ifa = &*cur;
            cur = ifa.ifa_next;
            let flags = ifa.ifa_flags as libc::c_int;
            let up = flags & libc::IFF_UP != 0 && flags & libc::IFF_RUNNING != 0;
            let plain = flags & libc::IFF_LOOPBACK == 0 && flags & libc::IFF_POINTOPOINT == 0;
            if !up || !plain || ifa.ifa_addr.is_null() || ifa.ifa_netmask.is_null() {
                continue;
            }
            if (*ifa.ifa_addr).sa_family as libc::c_int != libc::AF_INET {
                continue;
            }
            let addr = &*(ifa.ifa_addr as *const libc::sockaddr_in);
            let mask = &*(ifa.ifa_netmask as *const libc::sockaddr_in);
            let name = CStr::from_ptr(ifa.ifa_name);
            out.push(Iface {
                name: name.to_string_lossy().into_owned(),
                index: libc::if_nametoindex(ifa.ifa_name),
                addr: Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr)),
                mask: Ipv4Addr::from(u32::from_be(mask.sin_addr.s_addr)),
            });
        }
        libc::freeifaddrs(head);
    }
    out
}

#[cfg(not(unix))]
pub fn interfaces() -> Vec<Iface> {
    Vec::new()
}

pub struct Advert(#[allow(dead_code)] platform::Handle);

pub fn advertise(
    iface: &Iface,
    name: &str,
    service: &str,
    port: u16,
    txt: &[u8],
) -> Option<Advert> {
    platform::register(iface.index, name, service, port, txt).map(Advert)
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{c_char, c_void, CString};

    type DNSServiceRef = *mut c_void;
    type Reply = extern "C" fn(
        DNSServiceRef,
        u32,
        i32,
        *const c_char,
        *const c_char,
        *const c_char,
        *mut c_void,
    );

    extern "C" fn replied(
        _: DNSServiceRef,
        _: u32,
        _: i32,
        _: *const c_char,
        _: *const c_char,
        _: *const c_char,
        _: *mut c_void,
    ) {
    }
    const NO_AUTO_RENAME: u32 = 0x8;

    #[link(name = "System")]
    extern "C" {
        fn DNSServiceRegister(
            sd_ref: *mut DNSServiceRef,
            flags: u32,
            interface_index: u32,
            name: *const c_char,
            regtype: *const c_char,
            domain: *const c_char,
            host: *const c_char,
            port: u16,
            txt_len: u16,
            txt_record: *const c_void,
            callback: Reply,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefDeallocate(sd_ref: DNSServiceRef);
    }

    pub struct Handle(DNSServiceRef);

    unsafe impl Send for Handle {}

    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { DNSServiceRefDeallocate(self.0) }
        }
    }

    pub fn register(
        index: u32,
        name: &str,
        service: &str,
        port: u16,
        txt: &[u8],
    ) -> Option<Handle> {
        let name = CString::new(name).ok()?;
        let service = CString::new(service).ok()?;
        let mut sd: DNSServiceRef = std::ptr::null_mut();
        let err = unsafe {
            DNSServiceRegister(
                &mut sd,
                NO_AUTO_RENAME,
                index,
                name.as_ptr(),
                service.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                port.to_be(),
                txt.len() as u16,
                txt.as_ptr() as *const c_void,
                replied,
                std::ptr::null_mut(),
            )
        };
        (err == 0 && !sd.is_null()).then_some(Handle(sd))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    pub struct Handle;

    pub fn register(
        _index: u32,
        _name: &str,
        _service: &str,
        _port: u16,
        _txt: &[u8],
    ) -> Option<Handle> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, addr: [u8; 4]) -> Iface {
        Iface {
            name: name.into(),
            index: 1,
            addr: Ipv4Addr::from(addr),
            mask: Ipv4Addr::new(255, 255, 255, 0),
        }
    }

    #[test]
    fn en0_wins_and_public_or_virtual_interfaces_do_not() {
        let all = vec![
            iface("bridge0", [192, 168, 2, 1]),
            iface("en5", [10, 0, 0, 4]),
            iface("en0", [192, 168, 1, 9]),
        ];
        assert_eq!(pick(&all).unwrap().name, "en0");
        let all = vec![
            iface("en0", [8, 8, 8, 8]),
            iface("en7", [10, 0, 0, 4]),
            iface("en5", [10, 0, 1, 4]),
        ];
        assert_eq!(pick(&all).unwrap().name, "en5");
        assert!(pick(&[iface("utun3", [10, 8, 0, 2])]).is_none());
    }

    #[test]
    fn only_the_same_subnet_is_held() {
        let i = iface("en0", [192, 168, 1, 9]);
        assert!(i.holds(Ipv4Addr::new(192, 168, 1, 200)));
        assert!(!i.holds(Ipv4Addr::new(192, 168, 2, 200)));
        assert!(!i.holds(Ipv4Addr::new(127, 0, 0, 1)));
    }
}
