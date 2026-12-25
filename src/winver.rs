//! Hangi Windows? Sürüme bağlı her karar buradan sorulur.

use std::sync::OnceLock;

#[link(name = "ntdll")]
unsafe extern "system" {
    // GetVersionEx uyumluluk katmanından geçer; bu gerçek sayıyı verir.
    fn RtlGetNtVersionNumbers(major: *mut u32, minor: *mut u32, build: *mut u32);
}

pub const OLDEST: u32 = 19041;

pub fn build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let (mut a, mut b, mut c) = (0, 0, 0);
        unsafe { RtlGetNtVersionNumbers(&mut a, &mut b, &mut c) };
        c & 0xffff
    })
}

pub fn is_11() -> bool {
    build() >= 22000
}
