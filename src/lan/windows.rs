//! Local IPv4 assignments, including point-to-point and virtual interfaces.
use std::net::Ipv4Addr;

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetIpAddrTable(table: *mut u32, bytes: *mut u32, sort: i32) -> u32;
}

pub(super) fn addresses() -> Vec<Ipv4Addr> {
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    const DISCONNECTED: u32 = 0x0008;
    const DELETED: u32 = 0x0040;

    let mut bytes = 1024u32;
    // Retry if an interface appeared while the table was being sized.
    for _ in 0..3 {
        let mut table = vec![0u32; (bytes as usize).div_ceil(4)];
        // SAFETY: the buffer is DWORD-aligned, writable for `bytes`, and not retained.
        match unsafe { GetIpAddrTable(table.as_mut_ptr(), &mut bytes, 0) } {
            0 => {
                // MIB_IPADDRTABLE: count, then rows of five DWORDs and two WORDs.
                // wType is the high WORD on Windows. dwAddr is in network byte order.
                return table[1..]
                    .chunks_exact(6)
                    .take(table[0] as usize)
                    .filter(|row| (row[5] >> 16) & (DISCONNECTED | DELETED) == 0)
                    .map(|row| Ipv4Addr::from(row[0].to_ne_bytes()))
                    .collect();
            }
            ERROR_INSUFFICIENT_BUFFER if (4..=16 * 1024 * 1024).contains(&bytes) => continue,
            _ => break,
        }
    }
    Vec::new()
}
