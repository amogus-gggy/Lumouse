#![no_std]

use core::arch::asm;

const DATA: u16 = 0x60;
const CONTROL: u16 = 0x64;
const OUTPUT_FULL: u8 = 1;
const INPUT_FULL: u8 = 2;
const AUX_DATA: u8 = 0x20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Motion {
    pub dx: i16,
    pub dy: i16,
    pub buttons: u8,
}

pub struct Decoder {
    packet: [u8; 3],
    next: usize,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub const fn new() -> Self {
        Self {
            packet: [0; 3],
            next: 0,
        }
    }

    pub fn push(&mut self, byte: u8) -> Option<Motion> {
        if self.next == 0 && byte & 8 == 0 {
            return None;
        }
        self.packet[self.next] = byte;
        self.next += 1;
        if self.next != self.packet.len() {
            return None;
        }
        self.next = 0;
        let [flags, dx, dy] = self.packet;
        if flags & 0xc0 != 0 {
            return Some(Motion {
                dx: 0,
                dy: 0,
                buttons: flags & 7,
            });
        }
        let dx = i16::from(dx) - if flags & 0x10 != 0 { 256 } else { 0 };
        let dy = i16::from(dy) - if flags & 0x20 != 0 { 256 } else { 0 };
        Some(Motion {
            dx,
            dy: -dy,
            buttons: flags & 7,
        })
    }
}

/// # Safety
///
/// Requires exclusive access to both i8042 ports during initialization.
/// Install the kernel IRQ handlers before unmasking the auxiliary IRQ.
pub unsafe fn enable() -> bool {
    for _ in 0..32 {
        if read(CONTROL) & OUTPUT_FULL == 0 {
            break;
        }
        read(DATA);
    }
    if !command(0xa8) || !command(0x20) {
        return false;
    }
    let Some(config) = response(false) else {
        return false;
    };
    if !command(0x60) || !write(DATA, (config | 2) & !0x20) {
        return false;
    }
    device_command(0xf6) && device_command(0xf4)
}

fn device_command(value: u8) -> bool {
    command(0xd4) && write(DATA, value) && response(true) == Some(0xfa)
}

fn command(value: u8) -> bool {
    write(CONTROL, value)
}

fn response(auxiliary: bool) -> Option<u8> {
    for _ in 0..100_000 {
        let status = read(CONTROL);
        if status & OUTPUT_FULL != 0 {
            let data = read(DATA);
            if (status & AUX_DATA != 0) == auxiliary {
                return Some(data);
            }
        }
        core::hint::spin_loop();
    }
    None
}

fn write(port: u16, value: u8) -> bool {
    for _ in 0..100_000 {
        if read(CONTROL) & INPUT_FULL == 0 {
            unsafe {
                asm!("out dx, al", in("dx") port, in("al") value, options(nostack, preserves_flags));
            }
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn read(port: u16) -> u8 {
    let value;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nostack, preserves_flags));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{Decoder, Motion};

    #[test]
    fn synchronizes_and_decodes_signed_motion() {
        let mut decoder = Decoder::new();
        assert_eq!(decoder.push(0), None);
        assert_eq!(decoder.push(0x19), None);
        assert_eq!(decoder.push(250), None);
        assert_eq!(
            decoder.push(7),
            Some(Motion {
                dx: -6,
                dy: -7,
                buttons: 1
            })
        );
        assert_eq!(decoder.push(0x28), None);
        assert_eq!(decoder.push(1), None);
        assert_eq!(
            decoder.push(0),
            Some(Motion {
                dx: 1,
                dy: 256,
                buttons: 0
            })
        );
    }
}
