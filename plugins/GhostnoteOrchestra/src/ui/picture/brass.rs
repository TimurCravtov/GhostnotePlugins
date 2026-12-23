//! Brass, lying on its side with the bell to the right.

use ghostnote_kit::ui::paint::*;

use super::pen::*;

/// The valves of a trumpet pressed for a note, as bits: the fewest that lower an open one to it.
/// `lowest` is the open note that the valves start from, the second of its overtones.
pub fn valves(note: u8, lowest: u8) -> u8 {
    // First, second, first and second, second and third, first and third, all.
    const DOWN: [u8; 7] = [0b000, 0b010, 0b001, 0b011, 0b110, 0b101, 0b111];
    DOWN[position(note, lowest)]
}

/// How many semitones a note is below the next note of the open tube, from 0 to 6.
pub fn position(note: u8, lowest: u8) -> usize {
    let open = [-12, 0, 7, 12, 16, 19, 24, 28, 31, 36];
    let up = open.iter().map(|o| lowest as i32 + o).find(|o| *o >= note as i32).unwrap_or(note as i32);
    (up - note as i32).clamp(0, 6) as usize
}

/// Where the valves of an instrument are.
pub const TRUMPET_VALVES: [f32; 3] = [-44.0, -6.0, 32.0];
pub const TUBA_VALVES: [f32; 3] = [-196.0, -160.0, -124.0];

fn valve(p: &mut Pen, x: f32, top: f32, bottom: f32, tone: Tone) {
    let r = 14.0;
    p.to(x, 0.0, 1.0, 90.0).lathe(&[(top, r - 3.0), (top + 7.0, r), (bottom - 8.0, r), (bottom, r - 5.0)], tone);
    for y in [top + 12.0, bottom - 14.0] {
        p.line(x - r, y, x + r, y, 1.4, tone.0.alpha(0.7));
        p.line(x - r + 2.0, y - 1.2, x + r - 4.0, y - 1.2, 0.7, tone.2.alpha(0.8));
    }
}

/// The top of a valve, `down` from 0 to 1.
pub fn button(p: &mut Pen, x: f32, top: f32, down: f32, lit: Option<Ink>) {
    let y = top - 17.0 + 11.0 * down;
    p.line(x, y, x, top, 4.0, SILVER.1);
    p.line(x - 1.0, y, x - 1.0, top, 1.0, SILVER.2);
    p.round(x - 9.0, y - 5.0, 18.0, 6.0, 2.6, lit.unwrap_or(Ink::hex(0xe9e6de)));
}

fn mouthpiece(p: &mut Pen, x: f32, y: f32, k: f32) {
    p.to(x, y, k, 0.0).lathe(&[(-34.0, 12.0), (-28.0, 11.0), (-18.0, 5.0), (0.0, 4.4)], SILVER);
}

/// The trumpet, and with `short` the cornet: wound tighter, with a deeper bell.
pub fn trumpet(p: &mut Pen, short: bool) {
    let (left, right, bell) = if short { (-150.0, 118.0, 252.0) } else { (-188.0, 176.0, 330.0) };
    let mouth = if short { -236.0 } else { -304.0 };
    // Lead pipe, tuning slide and the way back.
    p.tube(&format!("M {mouth} -20 L {right} -20 C {} -20 {} 30 {right} 30 L 40 30", right + 44.0, right + 44.0), 9.0, GOLD);
    if short {
        p.tube("M 96 30 C 130 30 130 6 96 6 L 60 6", 8.0, GOLD);
    }
    p.tube(&format!("M -48 30 L {left} 30 C {} 30 {} -27 {left} -27", left - 46.0, left - 46.0), 10.5, GOLD);
    let flare = if short { 1.16 } else { 1.0 };
    p.to(0.0, -27.0, 1.0, 0.0).lathe(&[(left, 5.4), (0.0, 7.0), (bell * 0.6, 12.0 * flare), (bell - 34.0, 27.0 * flare), (bell - 6.0, 56.0), (bell, 60.0)], GOLD);
    p.to(bell, -27.0, 1.0, 0.0).band(0.0, 60.5, 5.0, GOLD);
    for x in [left + 30.0, right - 36.0] {
        p.line(x, -20.0, x, 28.0, 3.2, GOLD.1);
    }
    for x in TRUMPET_VALVES {
        valve(p, x, -50.0, 62.0, GOLD);
    }
    p.tube("M 46 6 L 100 6 C 116 6 116 18 100 18 L 46 18", 6.0, GOLD);
    p.tube("M -60 8 L -92 8", 7.0, GOLD);
    p.stroke(ellipse(66.0, -42.0, 9.0, 9.0), 3.0, GOLD.1);
    mouthpiece(p, mouth + 4.0, -20.0, 1.0);
}

pub fn horn(p: &mut Pen) {
    p.tube("M -236 -58 C -160 -52 -110 -66 -60 -72 C 20 -84 86 -50 88 6 C 90 62 40 86 -10 84 C -64 82 -92 44 -88 4 C -84 -40 -40 -64 0 -62", 12.0, GOLD);
    p.tube("M 0 -62 C 44 -60 70 -28 68 8 C 66 46 34 64 -4 64 C -40 62 -66 38 -66 6 C -66 -22 -44 -42 -14 -44", 10.0, GOLD);
    p.tube("M -40 30 L -40 -14 C -40 -26 -20 -26 -20 -14 L -20 32 C -20 44 0 44 0 32 L 0 -16 C 0 -28 20 -28 20 -16 L 20 34", 7.5, GOLD);
    p.tube("M 34 -44 C 100 -52 118 -6 150 20", 19.0, GOLD);
    // The bell looks at us, and down into it.
    p.fill(ellipse(174.0, 6.0, 90.0, 88.0), SHADOW);
    p.shade(ellipse(170.0, 0.0, 88.0, 86.0), (100.0, -86.0), (230.0, 86.0), &[(0.0, GOLD.2), (0.35, GOLD.1), (0.7, GOLD.0.mix(GOLD.1, 0.4)), (1.0, GOLD.1)]);
    p.glow(ellipse(168.0, 0.0, 82.0, 80.0), 150.0, 10.0, 84.0, &[(0.0, Ink::hex(0x080501)), (0.18, Ink::hex(0x1c1003)), (0.5, GOLD.0), (0.78, GOLD.1), (0.9, GOLD.2), (1.0, GOLD.1)]);
    p.stroke(ellipse(170.0, 0.0, 88.0, 86.0), 2.2, GOLD.2.alpha(0.8));
    for (x, y) in [(-46.0, -20.0), (-14.0, -26.0), (18.0, -24.0)] {
        p.cap(x, y, 13.0, SILVER);
        p.circle(x, y, 2.4, SILVER.0);
    }
    for i in 0..3 {
        let x = -112.0 + 6.0 * i as f32;
        let y = -34.0 + 15.0 * i as f32;
        p.line(x, y, x + 60.0, y + 2.0, 6.0, SILVER.0);
        p.line(x, y - 0.8, x + 60.0, y + 1.2, 4.0, SILVER.1);
        p.line(x + 2.0, y - 1.8, x + 56.0, y, 1.0, SILVER.2);
    }
    p.to(-236.0, -58.0, 1.0, 5.0).lathe(&[(-44.0, 10.0), (-38.0, 9.0), (-24.0, 5.0), (0.0, 4.4)], SILVER);
}

/// Everything but the part that slides. `big` is the bass trombone, with a valve on its bell.
pub fn trombone(p: &mut Pen, big: bool) {
    let (r, flare) = if big { (6.6, 70.0) } else { (5.4, 60.0) };
    p.tube("M -196 62 L -300 62 C -372 62 -372 -26 -300 -26 L -290 -26", r * 2.0, GOLD);
    if big {
        p.tube("M -270 -26 C -270 26 -170 26 -170 -4 C -170 -22 -236 -20 -236 10", 9.0, GOLD);
        p.cap(-270.0, -26.0, 17.0, SILVER);
    }
    p.to(0.0, -26.0, 1.0, 0.0).lathe(&[(-304.0, r), (-160.0, r * 1.25), (-40.0, r * 2.2), (24.0, 27.0), (56.0, flare - 4.0), (62.0, flare)], GOLD);
    p.to(62.0, -26.0, 1.0, 0.0).band(0.0, flare + 0.5, 5.0, GOLD);
    for x in [-324.0, -214.0] {
        p.line(x, -26.0, x, 62.0, 4.0, GOLD.1);
        p.line(x - 0.8, -26.0, x - 0.8, 62.0, 1.0, GOLD.2);
    }
    for y in [30.0, 62.0] {
        p.tube(&format!("M -206 {y} L 180 {y}"), 6.0, SILVER);
    }
    p.line(-200.0, 30.0, -200.0, 62.0, 5.0, GOLD.1);
    mouthpiece(p, -206.0, 30.0, 1.15);
}

/// The slide, `out` from 0 to 1.
pub fn slide(p: &mut Pen, out: f32) {
    let x = -170.0 + 150.0 * out;
    let end = 214.0 + 150.0 * out;
    p.tube(&format!("M {x} 30 L {end} 30 C {} 30 {} 62 {end} 62 L {x} 62", end + 24.0, end + 24.0), 9.5, GOLD);
    for y in [30.0, 62.0] {
        p.to(x, y, 1.0, 0.0).band(0.0, 6.4, 12.0, SILVER);
    }
    p.line(x + 14.0, 30.0, x + 14.0, 62.0, 5.0, GOLD.0);
    p.line(x + 13.4, 30.0, x + 13.4, 62.0, 2.6, GOLD.2);
}

pub fn tuba(p: &mut Pen) {
    p.tube("M -300 -14 C -262 -10 -262 40 -210 46 L 60 48 C 120 48 122 78 60 78 L -230 78 C -330 78 -346 -78 -230 -78 L -60 -78", 14.0, GOLD);
    p.tube("M -210 20 C -210 62 -170 62 -160 34 M -140 30 C -140 64 -90 64 -90 24", 9.0, GOLD);
    p.tube("M -96 52 C 10 56 70 40 72 4 C 74 -40 10 -60 -70 -58 C -150 -56 -250 -58 -262 -20 C -272 20 -240 28 -226 28", 25.0, GOLD);
    p.lathe(&[(-250.0, 26.0), (-120.0, 33.0), (60.0, 40.0), (190.0, 47.0), (268.0, 66.0), (300.0, 88.0), (306.0, 91.0)], GOLD);
    p.to(306.0, 0.0, 1.0, 0.0).band(0.0, 91.0, 6.0, GOLD);
    for x in TUBA_VALVES {
        valve(p, x, -34.0, 50.0, SILVER);
    }
    p.to(-300.0, -14.0, 1.25, 8.0).lathe(&[(-34.0, 13.0), (-28.0, 12.0), (-16.0, 5.4), (0.0, 5.0)], SILVER);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valves_and_slides_are_where_players_have_them() {
        // Written C, D, E, F, G of a trumpet in B flat, as they sound.
        let down: Vec<u8> = [58, 60, 62, 63, 65].iter().map(|n| valves(*n, 58)).collect();
        assert_eq!(down, [0b000, 0b101, 0b011, 0b001, 0b000]);
        assert_eq!([58, 57, 56, 53, 52].map(|n| position(n, 46)), [0, 1, 2, 0, 1]);
    }
}
