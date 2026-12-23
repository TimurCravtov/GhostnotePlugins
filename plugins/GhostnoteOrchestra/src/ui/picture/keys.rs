//! Harp, keyboard instruments and the choir.

use ghostnote_kit::ui::paint::*;

use super::is_black;
use super::pen::*;

const HARP: (u8, u8) = (24, 103);

/// The string of a note, from the neck to the sound board. A harp has none for the black keys; its
/// pedals tune the one below.
pub fn harp_string(note: u8) -> (f32, f32, f32) {
    let note = if is_black(note) { note - 1 } else { note }.clamp(HARP.0, HARP.1);
    let place = (HARP.0..note).filter(|n| !is_black(*n)).count() as f32;
    let t = place / 46.0;
    let x = -352.0 + 700.0 * t;
    (x, neck_y(t), board_y(t))
}

fn neck_y(t: f32) -> f32 {
    -66.0 + 20.0 * (std::f32::consts::PI * (0.15 + 0.95 * t)).sin()
}

fn board_y(t: f32) -> f32 {
    84.0 - 92.0 * t.powf(1.25)
}

pub fn harp(p: &mut Pen) {
    let wood = Tone::hex(0x3a2208, 0xb07b2c, 0xffe3a0);
    let curve = |f: fn(f32) -> f32, dy: f32| {
        (0..=24).map(|i| i as f32 / 24.0).map(|t| format!("{} {}", -352.0 + 716.0 * t, f(t) + dy)).collect::<Vec<_>>().join(" L ")
    };
    // The body behind the sound board.
    p.shade(svg(&format!("M {} L 372 14 C 330 40 250 84 120 100 L -352 100 Z", curve(board_y, 0.0))), (0.0, 0.0), (60.0, 100.0), &[(0.0, Ink::hex(0xd9a765)), (0.5, Ink::hex(0x9a6428)), (1.0, Ink::hex(0x3b200b))]);
    p.tube(&format!("M {}", curve(board_y, 0.0)), 6.0, wood);
    p.tube(&format!("M -380 {} L {}", neck_y(0.0) - 6.0, curve(neck_y, -11.0)), 17.0, wood);
    p.tube(&format!("M 362 {} C 398 {} 402 -28 368 4", neck_y(1.0) - 11.0, neck_y(1.0) - 6.0), 16.0, wood);
    p.to(-382.0, 0.0, 1.0, 90.0).lathe(&[(-92.0, 19.0), (-78.0, 21.0), (-68.0, 13.0), (60.0, 12.0), (74.0, 20.0), (92.0, 22.0)], wood);
    for dy in [-3.6, 0.0, 3.6] {
        p.line(-382.0 + dy, -62.0, -382.0 + dy, 56.0, 0.8, Ink(60, 34, 8, 0.6));
    }
    for n in (HARP.0..=HARP.1).filter(|n| !is_black(*n)) {
        let (x, y0, y1) = harp_string(n);
        p.circle(x, y0 - 5.0, 2.2, Ink::hex(0xe8e8e8));
        p.line(x + 1.2, y0 + 2.0, x + 1.2, y1, 1.2, Ink(0, 0, 0, 0.35));
        // Players find their way by the red and the black ones.
        let ink = match n % 12 {
            0 => Ink::hex(0xd8513d),
            5 => Ink::hex(0x54565c),
            _ => Ink::hex(0xdcd6c6),
        };
        p.line(x, y0 - 4.0, x, y1, 1.9 - 1.0 * (n - HARP.0) as f32 / 79.0, ink);
    }
}

/// Where the keys of a grand seen from above are, on its left side from the lowest at the bottom.
pub fn grand_key(note: u8, range: (u8, u8)) -> [f32; 4] {
    let h = 164.0 / (range.1 - range.0 + 1) as f32;
    [-262.0, 82.0 - h * (note.clamp(range.0, range.1) - range.0 + 1) as f32, 44.0, h]
}

/// The string of a key.
pub fn grand_string(note: u8, range: (u8, u8)) -> (f32, f32, f32, f32) {
    let t = (note.clamp(range.0, range.1) - range.0) as f32 / (range.1 - range.0) as f32;
    let [_, y, _, h] = grand_key(note, range);
    let y = y + h * 0.5;
    // The straight side is that of the low strings.
    (-176.0, y * 0.93, -176.0 + 404.0 * 2f32.powf(-2.6 * t), (y * 0.93 - 6.0 * (1.0 - t)).max(-80.0))
}

/// A grand piano from above, or a harpsichord: narrower, painted, with a rose.
pub fn grand(p: &mut Pen, range: (u8, u8), harpsichord: bool) {
    let shape = |g: f32| {
        svg(&format!(
            "M {} {} L {} {} C {} {} {} {} {} {} C {} {} {} {} {} {} L {} {} Z",
            -270.0 - g, -86.0 - g, -110.0, -86.0 - g,
            -10.0, -86.0 - g, 20.0 + g, -20.0 - g, 130.0 + g, -14.0 - g,
            250.0 + g, -8.0 - g, 276.0 + g, 86.0 + g, 190.0, 86.0 + g,
            -270.0 - g, 86.0 + g,
        ))
    };
    let (rim, light, bed) = if harpsichord {
        (Ink::hex(0x12352c), Ink::hex(0xc9a24a), [Ink::hex(0xe5c58c), Ink::hex(0xb98a4a)])
    } else {
        (Ink::hex(0x0b0b0c), Ink::hex(0x7b7d80), [Ink::hex(0xd6a85e), Ink::hex(0x8a5a22)])
    };
    p.fill(shape(5.0), SHADOW);
    p.fill(shape(3.0), rim);
    p.stroke(shape(3.0), 1.2, light.alpha(0.8));
    p.shade(shape(-6.0), (-180.0, -80.0), (240.0, 80.0), &[(0.0, bed[0]), (1.0, bed[1])]);
    if harpsichord {
        p.circle(60.0, 40.0, 17.0, Ink::hex(0x2a1508));
        for i in 0..6 {
            let (s, k) = (i as f32 * std::f32::consts::TAU / 6.0).sin_cos();
            p.stroke(ellipse(60.0 + 7.0 * k, 40.0 + 7.0 * s, 7.0, 7.0), 1.4, Ink::hex(0xe3bd62));
        }
        p.stroke(ellipse(60.0, 40.0, 17.0, 17.0), 2.4, Ink::hex(0xe3bd62));
    } else {
        // The iron frame, with its struts along the strings.
        p.stroke(shape(-11.0), 9.0, Ink::hex(0xb48a3a));
        p.stroke(shape(-10.0), 1.6, Ink::hex(0xffe2a0));
        for (y, x) in [(-46.0, -52.0), (-8.0, 60.0), (28.0, 214.0), (56.0, 238.0)] {
            p.line(-170.0, y, x, y - 3.0, 5.0, Ink::hex(0x8a6424));
            p.line(-170.0, y - 1.4, x, y - 4.4, 1.6, Ink::hex(0xffe2a0));
        }
    }
    for n in range.0..=range.1 {
        let (x0, y0, x1, y1) = grand_string(n, range);
        let copper = n < range.0 + 24 && !harpsichord;
        p.line(x0, y0, x1, y1, if copper { 1.1 } else { 0.6 }, if copper { Ink::hex(0xb8693a) } else { Ink(250, 250, 245, 0.75) });
    }
    p.shade(rounded(-190.0, -80.0, 16.0, 160.0, 2.0), (-190.0, 0.0), (-174.0, 0.0), &[(0.0, Ink::hex(0x1a1a1a)), (0.5, Ink::hex(0x7a2a20)), (1.0, Ink::hex(0x1a1a1a))]);
    p.round(-220.0, -84.0, 30.0, 168.0, 1.0, rim);
    // White and black are the other way round on many harpsichords.
    let (white, black) = if harpsichord { (Ink::hex(0x1d1a18), Ink::hex(0xe9e2d0)) } else { (Ink::hex(0xefece4), Ink::hex(0x0d0d0d)) };
    p.round(-264.0, -83.0, 48.0, 166.0, 1.0, white);
    for n in range.0..=range.1 {
        let [x, y, w, h] = grand_key(n, range);
        if is_black(n) {
            p.round(x + w * 0.36, y, w * 0.64, h, 0.4, black);
        } else {
            p.line(x, y + h * 0.5, x + w * 0.34, y + h * 0.5, 0.35, black.alpha(0.25));
        }
    }
}

/// Where the keys of the celesta are.
pub fn celesta_key(note: u8, (low, high): (u8, u8)) -> [f32; 4] {
    let whites = (low..=high).filter(|n| !is_black(*n)).count() as f32;
    let w = 380.0 / whites;
    let place = (low..note).filter(|n| !is_black(*n)).count() as f32;
    if is_black(note) { [-190.0 + w * place - w * 0.3, -4.0, w * 0.6, 17.0] } else { [-190.0 + w * place, -4.0, w, 28.0] }
}

pub fn celesta(p: &mut Pen, range: (u8, u8)) {
    let wood = [(0.0, Ink::hex(0x8a5128)), (0.5, Ink::hex(0x5e3216)), (1.0, Ink::hex(0x2c1508))];
    p.round(-222.0, -80.0, 452.0, 174.0, 5.0, SHADOW);
    p.shade(rounded(-226.0, -84.0, 452.0, 176.0, 5.0), (0.0, -84.0), (0.0, 92.0), &wood);
    p.shade(rounded(-236.0, -90.0, 472.0, 14.0, 4.0), (0.0, -90.0), (0.0, -76.0), &[(0.0, Ink::hex(0xc98a52)), (1.0, Ink::hex(0x4a2811))]);
    for (x, y, w, h) in [(-206.0, -68.0, 196.0, 48.0), (10.0, -68.0, 196.0, 48.0), (-206.0, 44.0, 412.0, 40.0)] {
        p.shade(rounded(x, y, w, h, 3.0), (0.0, y), (0.0, y + h), &[(0.0, Ink::hex(0x331a0a)), (1.0, Ink::hex(0x754320))]);
        p.stroke(rounded(x, y, w, h, 3.0), 1.4, Ink::hex(0xb27a48).alpha(0.7));
    }
    p.shade(rounded(-214.0, -12.0, 428.0, 44.0, 3.0), (0.0, -12.0), (0.0, 32.0), &[(0.0, Ink::hex(0x120905)), (1.0, Ink::hex(0x6a3c1c))]);
    for black in [false, true] {
        for n in (range.0..=range.1).filter(|n| is_black(*n) == black) {
            let [x, y, w, h] = celesta_key(n, range);
            p.round(x + 0.4, y, w - 0.8, h, 1.4, if black { Ink::hex(0x111111) } else { Ink::hex(0xeeeae0) });
        }
    }
}

/// The pipe of a note. The tall ones are in front on the left.
pub fn pipe(note: u8, (low, high): (u8, u8)) -> [f32; 4] {
    let note = note.clamp(low, high);
    let w = 770.0 / (high - low + 1) as f32;
    let long = 40.0 + 122.0 * 2f32.powf(-((note - low) as f32) / 26.0);
    [-385.0 + w * (note - low) as f32, 72.0 - long, w, long]
}

pub fn organ(p: &mut Pen, range: (u8, u8)) {
    for n in range.0..=range.1 {
        let [x, y, w, h] = pipe(n, range);
        p.shade(rounded(x + 0.5, y, w - 1.0, h, 1.0), (x, 0.0), (x + w, 0.0), &[(0.0, SILVER.0), (0.35, SILVER.2), (0.6, SILVER.1), (1.0, SILVER.0)]);
        p.fill(ellipse(x + w * 0.5, y + 0.6, w * 0.5 - 0.6, 1.8), Ink::hex(0x0a0a0a));
        // The mouth, with its lip.
        p.fill(svg(&format!("M {} 50 L {} 34 L {} 50 Z", x + w * 0.16, x + w * 0.5, x + w * 0.84)), SILVER.0.mix(SILVER.1, 0.4));
        p.round(x + w * 0.14, 50.0, w * 0.72, 3.4, 0.6, Ink::hex(0x050505));
        p.fill(svg(&format!("M {} 60 L {} 60 L {} 74 L {} 74 Z", x + 0.5, x + w - 0.5, x + w * 0.64, x + w * 0.36)), SILVER.0);
    }
    p.shade(rounded(-394.0, 71.0, 788.0, 24.0, 2.0), (0.0, 71.0), (0.0, 95.0), &[(0.0, Ink::hex(0xa8713c)), (0.2, Ink::hex(0x6b3e1a)), (1.0, Ink::hex(0x261206))]);
    for x in [-392.0, 384.0] {
        p.shade(rounded(x, -91.0, 9.0, 184.0, 2.0), (x, 0.0), (x + 9.0, 0.0), &[(0.0, Ink::hex(0xa8713c)), (1.0, Ink::hex(0x2c1608))]);
    }
}

/// Where the singers stand: the back row first.
pub fn singers() -> [(f32, f32, f32); 11] {
    std::array::from_fn(|i| if i < 6 { (-275.0 + 110.0 * i as f32, -38.0, 0.86) } else { (-220.0 + 110.0 * (i - 6) as f32, -8.0, 1.0) })
}

pub fn choir(p: &mut Pen, women: bool) {
    const SKIN: [u32; 5] = [0xe0b08c, 0xb87f58, 0xf0c8a6, 0x8a5a3c, 0xd29c74];
    const HAIR: [u32; 5] = [0x2a1a12, 0x120d0b, 0x8a5a2c, 0x0d0a09, 0x4b2c1a];
    for (i, (x, y, k)) in singers().into_iter().enumerate() {
        let mut p = p.to(x, y, k, 0.0);
        let (skin, hair) = (Ink::hex(SKIN[i % 5]), Ink::hex(HAIR[(i * 3 + 1) % 5]));
        let (robe, fold, collar) = if women { (0x6a1626, 0x2b070e, 0xe9dfc8) } else { (0x1f2430, 0x090b10, 0xe8e8e8) };
        if women {
            p.fill(ellipse(0.0, 2.0, 19.0, 26.0), hair);
        }
        p.shade(svg("M -46 104 C -48 44 -40 34 -14 28 L 14 28 C 40 34 48 44 46 104 Z"), (-20.0, 20.0), (30.0, 104.0), &[(0.0, Ink::hex(robe)), (1.0, Ink::hex(fold))]);
        p.round(-6.5, 12.0, 13.0, 20.0, 5.0, skin.mix(Ink::hex(0), 0.28));
        p.fill(svg("M -13 28 L 0 48 L 13 28 L 7 26 L 0 34 L -7 26 Z"), Ink::hex(collar));
        if !women {
            p.fill(svg("M -8 37 L 0 41 L 8 37 L 8 46 L 0 42 L -8 46 Z"), Ink::hex(0x0b0b0b));
        }
        p.glow(ellipse(0.0, 0.0, 14.5, 18.0), -5.0, -7.0, 27.0, &[(0.0, skin.mix(Ink::hex(0xffffff), 0.15)), (0.6, skin), (1.0, skin.mix(Ink::hex(0), 0.4))]);
        p.fill(if women { svg("M -17 4 C -20 -28 20 -28 17 4 C 12 -10 4 -13 -4 -12 C -11 -11 -14 -6 -17 4 Z") } else { svg("M -15 -2 C -18 -26 18 -26 15 -2 C 12 -11 6 -12 0 -12 C -6 -12 -12 -11 -15 -2 Z") }, hair);
        for side in [-1.0f32, 1.0] {
            p.stroke(svg(&format!("M {} -1 Q {} 1.6 {} -1", side * 5.5 - 2.6, side * 5.5, side * 5.5 + 2.6)), 1.1, hair);
        }
        p.fill(ellipse(0.0, 9.6, 3.0, 3.8), Ink::hex(0x4a1714));
        // The music.
        p.shade(svg("M -25 60 L 0 66 L 25 60 L 25 84 L 0 90 L -25 84 Z"), (-25.0, 60.0), (25.0, 90.0), &[(0.0, Ink::hex(0x2d2d2f)), (1.0, Ink::hex(0x0d0d0e))]);
        p.line(0.0, 66.0, 0.0, 90.0, 1.0, Ink::hex(0x56565a));
        p.stroke(svg("M -24 59 L 0 65 L 24 59"), 2.0, Ink::hex(0xf2eee2));
    }
}
