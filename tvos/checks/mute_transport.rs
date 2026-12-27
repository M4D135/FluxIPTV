//! Prepare the original 36-segment test chart for silent simulator runs.
//! This specific fixture uses PID 256 for video and 257 for AAC. Never use
//! this filter on provider media. The demuxer can still see the PMT entry,
//! but there is no AAC payload or other media in the resulting stream.
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let mut muted = Vec::new();
    let mut skipped = 0;
    for packet in data.chunks(188) {
        assert_eq!(packet.len(), 188);
        assert_eq!(packet[0], 0x47);
        match u16::from_be_bytes([packet[1] & 31, packet[2]]) {
            0 | 17 | 256 | 4096 => muted.extend_from_slice(packet),
            257 => skipped += 1,
            _ => panic!("Unexpected PID in local fixture"),
        }
    }
    assert_eq!(skipped, 1225);
    println!(
        "Mire locale sans audio, {skipped} paquets AAC retirés, {} octets conservés",
        muted.len()
    );
    std::fs::write(&args[2], muted).unwrap();
}
