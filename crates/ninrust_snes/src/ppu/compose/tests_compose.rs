use super::compose_line;
use crate::ppu::PpuRegs;
use crate::ppu::layers::{LayerPixel, LineLayers};

const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;

fn px(color: u16, priority: u8) -> LayerPixel {
    LayerPixel {
        color,
        opaque: true,
        priority,
        math: true,
    }
}

fn regs() -> PpuRegs {
    PpuRegs {
        inidisp: 0x0F,
        tm: 0x1F,
        ..Default::default()
    }
}

fn run(r: &PpuRegs, l: &LineLayers) -> [[u8; 4]; 256] {
    let mut out = [[0u8; 4]; 256];
    compose_line(r, l, &mut out);
    out
}

fn rgb5(c: u16) -> [u8; 4] {
    let e = |v: u16| ((v & 31) << 3 | (v & 31) >> 2) as u8;
    [e(c), e(c >> 5), e(c >> 10), 255]
}

#[test]
fn mode1_priority_with_and_without_bg3_bit() {
    let mut l = LineLayers::new();
    l.bg[0][0] = px(RED, 0);
    l.bg[2][0] = px(GREEN, 1);
    let mut r = regs();
    r.bgmode = 1;
    assert_eq!(run(&r, &l)[0], rgb5(RED));
    r.bgmode = 0x09;
    assert_eq!(run(&r, &l)[0], rgb5(GREEN));
}

#[test]
fn sprite_priority_2_over_unprioritised_bg1() {
    let mut l = LineLayers::new();
    l.bg[0][0] = px(RED, 0);
    l.obj[0] = px(BLUE, 2);
    let mut r = regs();
    r.bgmode = 1;
    assert_eq!(run(&r, &l)[0], rgb5(BLUE));
}

#[test]
fn window1_inverted_masks_layer() {
    let mut l = LineLayers::new();
    l.bg[0].fill(px(RED, 0));
    let mut r = regs();
    r.bgmode = 1;
    r.wsel[0] = 0x03; // BG1: window 1 enabled, inverted
    r.wh = [10, 20, 0, 0];
    r.tmw = 1;
    let o = run(&r, &l);
    assert_eq!(o[15], rgb5(RED)); // inside window, inverted -> not masked
    assert_eq!(o[5], rgb5(0)); // outside -> masked
}

#[test]
fn xor_of_two_windows() {
    let mut l = LineLayers::new();
    l.bg[0].fill(px(RED, 0));
    let mut r = regs();
    r.bgmode = 1;
    r.wsel[0] = 0x0A; // both windows enabled
    r.wbglog = 2; // XOR
    r.wh = [10, 30, 20, 40];
    r.tmw = 1;
    let o = run(&r, &l);
    assert_eq!(o[15], rgb5(0)); // only W1 -> masked
    assert_eq!(o[25], rgb5(RED)); // both -> XOR false
    assert_eq!(o[35], rgb5(0)); // only W2
    assert_eq!(o[50], rgb5(RED)); // neither
}

fn math_setup(color: u16, sub: u16) -> (PpuRegs, LineLayers) {
    let mut l = LineLayers::new();
    l.bg[0][0] = px(color, 0);
    l.bg[1][0] = px(sub, 0);
    let mut r = regs();
    r.bgmode = 1;
    r.tm = 1;
    r.ts = 2;
    r.cgwsel = 2;
    r.cgadsub = 0x01;
    (r, l)
}

#[test]
fn add_and_subtract_with_half() {
    let (mut r, l) = math_setup(0x0008 | (0x08 << 5), 0x0004);
    assert_eq!(run(&r, &l)[0], rgb5(0x000C | (0x08 << 5)));
    r.cgadsub = 0x41;
    assert_eq!(run(&r, &l)[0], rgb5(0x0006 | (0x04 << 5)));
    r.cgadsub = 0xC1;
    assert_eq!(run(&r, &l)[0], rgb5(0x0002 | (0x04 << 5)));
}

#[test]
fn subtract_saturates_to_zero() {
    let (mut r, l) = math_setup(0x0001, 0x001F);
    r.cgadsub = 0x81;
    assert_eq!(run(&r, &l)[0], rgb5(0));
}

#[test]
fn fixed_color_math() {
    let (mut r, l) = math_setup(0x0001, 0x001F);
    r.cgwsel = 0;
    r.fixed = [4, 0, 0];
    assert_eq!(run(&r, &l)[0], rgb5(0x0005));
}

#[test]
fn sprite_palette_0_to_3_gets_no_math() {
    let mut l = LineLayers::new();
    l.obj[0] = LayerPixel {
        color: 0x0001,
        opaque: true,
        priority: 3,
        math: false,
    };
    let mut r = regs();
    r.tm = 0x10;
    r.cgadsub = 0x10;
    r.fixed = [4, 0, 0];
    assert_eq!(run(&r, &l)[0], rgb5(0x0001));
    l.obj[0].math = true;
    assert_eq!(run(&r, &l)[0], rgb5(0x0005));
}

#[test]
fn clip_to_black_inside_color_window() {
    let mut l = LineLayers::new();
    l.bg[0].fill(px(RED, 0));
    let mut r = regs();
    r.bgmode = 1;
    r.tm = 1;
    r.wsel[2] = 0x20; // colour window: window 1 enabled
    r.wh = [10, 20, 0, 0];
    r.cgwsel = 0x80; // mode 2: black inside
    let o = run(&r, &l);
    assert_eq!(o[15], rgb5(0));
    assert_eq!(o[5], rgb5(RED));
    r.cgwsel = 0x40; // mode 1: black outside
    let o = run(&r, &l);
    assert_eq!(o[5], rgb5(0));
    assert_eq!(o[15], rgb5(RED));
}

#[test]
fn pseudo_hires_averages_pair() {
    let (mut r, l) = math_setup(0x001F, 0x0000);
    r.cgadsub = 0;
    r.setini = 0x08;
    let o = run(&r, &l);
    // main red averaged with the sub screen (opaque BG2, colour 0 = black)
    assert_eq!(o[0][0], rgb5(RED)[0] / 2);
}

#[test]
fn brightness_levels() {
    let mut l = LineLayers::new();
    l.backdrop = RED;
    let mut r = PpuRegs::default();
    assert_eq!(run(&r, &l)[0], [0, 0, 0, 255]);
    r.inidisp = 15;
    assert_eq!(run(&r, &l)[0], rgb5(RED));
    r.inidisp = 7;
    assert_eq!(run(&r, &l)[0][0], rgb5(RED)[0] / 2);
}
