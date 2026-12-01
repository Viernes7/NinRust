//! The project's own boot program for the SPC700 (written from the documented protocol).
//!
//! It lives at `$FFC0..=$FFFF`; the last two bytes are the reset vector (`$FFC0`).
//! Protocol: clear direct page, publish `$AA`/`$BB` on ports 0/1, wait until the host writes
//! `$CC` on port 0 (any other value is ignored: games write `$FF` and the like first), then
//! handle commands. A command carries a destination address (ports 2/3) and a mode (port 1:
//! non-zero = receive a block, zero = jump to the address). Block bytes arrive on port 1 with
//! an index on port 0 which is echoed back. Difference from the original: a block continues
//! past 256 bytes by bumping the pointer.
//!
//! Zero-page variable: `$00/$01` destination pointer. Register X holds the last value seen on
//! port 0 (so a change is detected), Y the expected block index. Ports: `$F4..$F7`
//! (host-written values when read, SMP-written values when written).

/// First address of the boot region.
pub const IPL_BASE: u16 = 0xFFC0;

/// The 64-byte boot program (60 bytes of code/padding + reset vector).
pub const IPL_ROM: [u8; 64] = [
    0xCD, 0xF0, //       FFC0 MOV X,#$F0        ; clear from $EF down to $00
    0xE8, 0x00, //       FFC2 MOV A,#$00
    0x1D, //             FFC4 clr: DEC X
    0xC6, //             FFC5 MOV (X),A         ; stores leave the flags alone
    0xD0, 0xFC, //       FFC6 BNE clr
    0xE8, 0xAA, //       FFC8 MOV A,#$AA
    0x8D, 0xBB, //       FFCA MOV Y,#$BB
    0xDA, 0xF4, //       FFCC MOVW $F4,YA       ; port0 = $AA, port1 = $BB
    0x78, 0xCC, 0xF4, // FFCE wait: CMP $F4,#$CC ; the first command must be $CC
    0xD0, 0xFB, //       FFD1 BNE wait
    0xF8, 0xF4, //       FFD3 cmd: MOV X,$F4    ; remember the command value
    0xBA, 0xF6, //       FFD5 MOVW YA,$F6       ; destination from ports 2/3
    0xDA, 0x00, //       FFD7 MOVW $00,YA
    0xE4, 0xF5, //       FFD9 MOV A,$F5         ; mode
    0xD8, 0xF4, //       FFDB MOV $F4,X         ; echo only after ALL inputs are read
    0xF0, 0x19, //       FFDD BEQ run           ; zero: execute
    0x8D, 0x00, //       FFDF MOV Y,#0          ; first index of the block
    0x3E, 0xF4, //       FFE1 spin: CMP X,$F4   ; wait for port 0 to change
    0xF0, 0xFC, //       FFE3 BEQ spin
    0x7E, 0xF4, //       FFE5 CMP Y,$F4         ; equals the expected index?
    0xD0, 0xEA, //       FFE7 BNE cmd           ; no: it is a command
    0xE4, 0xF5, //       FFE9 MOV A,$F5         ; data byte
    0xD7, 0x00, //       FFEB MOV [$00]+Y,A     ; store at pointer + index
    0xCB, 0xF4, //       FFED MOV $F4,Y         ; echo index
    0xDD, //             FFEF MOV A,Y
    0x5D, //             FFF0 MOV X,A           ; remember it
    0xFC, //             FFF1 INC Y
    0xD0, 0xED, //       FFF2 BNE spin
    0xAB, 0x01, //       FFF4 INC $01           ; index wrapped: next 256 bytes
    0x2F, 0xE9, //       FFF6 BRA spin
    0xCD, 0x00, //       FFF8 run: MOV X,#0
    0x1F, 0x00, 0x00, // FFFA JMP [$0000+X]
    0x00, //             FFFD NOP (padding)
    0xC0, 0xFF, //       FFFE reset vector -> $FFC0
];
