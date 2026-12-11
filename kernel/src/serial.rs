//! Kernel log output on the first serial port (COM1, 16550 UART).

use core::fmt::{self, Write};
use spin::Mutex;
use x86_64::instructions::port::Port;

const COM1: u16 = 0x3f8;

struct SerialPort;

static SERIAL: Mutex<SerialPort> = Mutex::new(SerialPort);

/// Configures COM1 for 115200 baud, 8 data bits, no parity, 1 stop bit.
pub fn init() {
    // SAFETY: these are the standard 16550 registers at the COM1 I/O ports.
    unsafe {
        Port::<u8>::new(COM1 + 1).write(0x00); // no interrupts
        Port::<u8>::new(COM1 + 3).write(0x80); // unlock the divisor registers
        Port::<u8>::new(COM1).write(0x01); // divisor low byte: 115200 baud
        Port::<u8>::new(COM1 + 1).write(0x00); // divisor high byte
        Port::<u8>::new(COM1 + 3).write(0x03); // 8N1, divisor locked again
        Port::<u8>::new(COM1 + 2).write(0xc7); // enable and clear the FIFOs
        Port::<u8>::new(COM1 + 4).write(0x03); // DTR and RTS on
    }
}

impl SerialPort {
    fn write_byte(&mut self, byte: u8) {
        // SAFETY: COM1 + 5 is the line status register, COM1 the data register.
        unsafe {
            // Bit 5: the transmit buffer has room.
            while Port::<u8>::new(COM1 + 5).read() & 0x20 == 0 {
                core::hint::spin_loop();
            }
            Port::<u8>::new(COM1).write(byte);
        }
    }
}

impl Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
        Ok(())
    }
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    SERIAL.lock().write_fmt(args).unwrap();
}

/// Releases the serial lock no matter who holds it.
///
/// # Safety
/// Only for the panic handler, where the holder will never run again.
pub unsafe fn force_unlock() {
    // SAFETY: guaranteed by the caller.
    unsafe { SERIAL.force_unlock() }
}

#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::serial::_print(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::kprint!("{}\n", format_args!($($arg)*)) };
}
