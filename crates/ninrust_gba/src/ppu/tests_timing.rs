use super::{FRAME_CYCLES, Ppu};

#[test]
fn dispstat_flags_across_line_and_frame() {
    let mut p = Ppu::new();
    assert_eq!(p.read_io16(4) & 3, 0);
    p.step(1005);
    assert_eq!(p.read_io16(4) & 2, 0);
    let e = p.step(1);
    assert!(e.hblank && e.hblank_dma);
    assert_eq!(p.read_io16(4) & 2, 2);
    p.step(226);
    assert_eq!((p.vcount(), p.line_cycle()), (1, 0));
    assert_eq!(p.read_io16(4) & 2, 0);
    p.step(159 * 1232);
    assert_eq!(p.vcount(), 160);
    assert_eq!(p.read_io16(4) & 1, 1);
    p.step(66 * 1232);
    assert_eq!(p.vcount(), 226);
    assert_eq!(p.read_io16(4) & 1, 1);
    p.step(1232);
    assert_eq!(p.vcount(), 227);
    assert_eq!(p.read_io16(4) & 1, 0);
    p.step(1232);
    assert_eq!(p.vcount(), 0);
}

#[test]
fn vblank_event_and_irq_edge() {
    let mut p = Ppu::new();
    let e = p.step(160 * 1232 - 1);
    assert!(!e.vblank && !e.irq_vblank);
    p.write_io16(4, 0x0008 | (50 << 8) | 0x20);
    let e = p.step(1);
    assert!(e.vblank && e.frame_done && e.irq_vblank);
    assert_eq!(p.frame_count(), 1);
    // vcount match fires when line 50 starts
    p.step(68 * 1232 - 1);
    let e = p.step(1);
    assert_eq!(p.vcount(), 0);
    assert!(!e.irq_vcount);
    let e = p.step(50 * 1232);
    assert!(e.irq_vcount);
    assert_eq!(p.read_io16(4) & 4, 4);
    let e = p.step(1232);
    assert!(!e.irq_vcount);
}

#[test]
fn hblank_irq_needs_enable() {
    let mut p = Ppu::new();
    assert!(!p.step(1006).irq_hblank);
    p.write_io16(4, 0x10);
    let e = p.step(1232);
    assert!(e.irq_hblank && e.hblank);
}

#[test]
fn huge_step_merges_events() {
    let mut p = Ppu::new();
    p.write_io16(4, 0x38);
    let e = p.step(FRAME_CYCLES * 3 + 5);
    assert!(e.hblank && e.hblank_dma && e.vblank && e.frame_done);
    assert!(e.irq_hblank && e.irq_vblank);
    assert_eq!(p.frame_count(), 3);
    assert_eq!((p.vcount(), p.line_cycle()), (0, 5));
    // hblank during VBlank is not a DMA trigger
    let mut q = Ppu::new();
    q.step(160 * 1232);
    let e = q.step(1006);
    assert!(e.hblank && !e.hblank_dma);
}
