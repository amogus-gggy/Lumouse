# Lumouse

A Rust PS/2 mouse driver for x86 Lumen. It enables the i8042 auxiliary
port and decodes the standard three-byte relative pointer packets.
The host kernel owns the controller ports and delivers auxiliary bytes to
the decoder.
