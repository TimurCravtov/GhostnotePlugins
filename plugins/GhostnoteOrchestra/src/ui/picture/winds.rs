//! Woodwinds, lying on their side with the mouthpiece to the left.

use ghostnote_kit::ui::paint::*;

use super::pen::*;

/// Keys on a tube from `from` to `to`, a gap after the hand of each, with the rod they turn on.
fn keys(p: &mut Pen, from: f32, to: f32, count: usize, r: f32, tone: Tone) {
    let step = (to - from) / (count as f32 + 0.6);
    p.line(from - step * 0.4, r * 1.25, to, r * 1.25, r * 0.36, tone.0);
    p.line(from - step * 0.4, r * 1.2, to, r * 1.2, r * 0.18, tone.2);
    for i in 0..count {
        let gap = if i >= count / 2 { 0.6 } else { 0.0 };
        let x = from + step * (i as f32 + gap);
        p.line(x, 0.0, x, r * 1.25, r * 0.4, tone.1);
        p.cap(x, 0.0, if i % 5 == 3 { r * 0.72 } else { r }, tone);
    }
}

/// A long key beside the tube.
fn lever(p: &mut Pen, x: f32, y: f32, len: f32, tone: Tone) {
    p.line(x, y + 1.4, x + len, y + 1.4, 4.0, SHADOW);
    p.line(x, y, x + len, y, 3.0, tone.1);
    p.line(x + 2.0, y - 0.7, x + len - 2.0, y - 0.7, 0.9, tone.2);
    p.cap(x + len, y, 5.6, tone);
}

pub fn flute(p: &mut Pen, len: f32, r: f32, body: Tone, metal: Tone) {
    let (a, b) = (-len * 0.5, len * 0.5);
    p.lathe(&[(a, r * 0.9), (a + 5.0, r), (a + len * 0.34, r), (b, r)], body);
    for x in [a + 12.0, a + len * 0.33, a + len * 0.35, b - len * 0.12, b - 3.0] {
        p.band(x, r + 1.6, 7.0, metal);
    }
    // The plate for the lips, and the hole that is blown across.
    let lip = a + len * 0.17;
    p.fill(ellipse(lip, 2.0, r * 2.6, r * 1.3), SHADOW);
    p.shade(ellipse(lip, 0.0, r * 2.5, r * 1.2), (lip, -r * 1.2), (lip, r * 1.2), &[(0.0, metal.2), (0.5, metal.1), (1.0, metal.0)]);
    p.fill(ellipse(lip, -r * 0.1, r * 0.72, r * 0.46), Ink::hex(0x0a0a0a));
    keys(p, a + len * 0.4, b - len * 0.02, 12, r * 0.98, metal);
    lever(p, a + len * 0.52, -r * 1.35, len * 0.06, metal);
    lever(p, b - len * 0.17, -r * 1.35, len * 0.07, metal);
}

/// The oboe, and with `horn` the English horn, whose bell is a bulb.
pub fn oboe(p: &mut Pen, horn: bool) {
    let a = if horn { -250.0 } else { -270.0 };
    if horn {
        p.tube("M -335 -34 C -310 -32 -290 -4 -248 0", 5.0, SILVER);
        p.to(-338.0, -34.5, 1.0, 4.0).lathe(&[(-34.0, 4.5), (-14.0, 3.6), (0.0, 3.0)], IVORY);
    } else {
        p.lathe(&[(-326.0, 5.0), (-304.0, 4.2), (-298.0, 2.6), (a, 3.4)], IVORY);
        p.band(-290.0, 4.4, 14.0, MAROON);
    }
    if horn {
        p.lathe(&[(a, 9.0), (a + 10.0, 11.0), (60.0, 14.0), (240.0, 16.0), (262.0, 18.0), (300.0, 31.0), (334.0, 17.0), (344.0, 16.0)], BLACKWOOD);
    } else {
        p.lathe(&[(a, 11.0), (a + 14.0, 8.5), (0.0, 12.5), (230.0, 15.0), (262.0, 17.0), (300.0, 28.0), (316.0, 29.0)], BLACKWOOD);
        p.band(314.0, 29.0, 4.0, SILVER);
    }
    for (x, r) in [(a + 3.0, 12.0), (-22.0, 14.5), (-14.0, 14.5), (252.0, 18.0)] {
        p.band(x, r, 5.0, SILVER);
    }
    keys(p, -210.0, -30.0, 6, 9.5, SILVER);
    keys(p, 10.0, 236.0, 7, 11.0, SILVER);
    for (x, y, len) in [(-226.0, -14.0, 44.0), (-120.0, -15.0, 60.0), (40.0, -18.0, 76.0), (150.0, -18.0, 62.0)] {
        lever(p, x, y, len, SILVER);
    }
}

pub fn clarinet(p: &mut Pen) {
    p.lathe(&[(-336.0, 2.0), (-300.0, 9.0), (-272.0, 11.0), (-266.0, 9.0)], BLACKWOOD);
    p.fill(svg("M -334 -1 L -292 -9 L -292 -3 Z"), Ink::hex(0xd9c08a));
    p.band(-290.0, 11.0, 20.0, SILVER);
    p.lathe(&[(-262.0, 14.0), (-236.0, 17.0), (-212.0, 14.0)], BLACKWOOD);
    p.lathe(&[(-210.0, 14.0), (0.0, 14.0), (224.0, 14.5), (262.0, 19.0), (306.0, 38.0), (318.0, 40.0)], BLACKWOOD);
    for (x, r) in [(-262.0, 15.0), (-211.0, 15.5), (2.0, 16.0), (10.0, 16.0), (232.0, 16.5), (316.0, 40.0)] {
        p.band(x, r, 5.0, SILVER);
    }
    p.line(-190.0, 16.0, 222.0, 16.0, 3.4, SILVER.0);
    p.line(-190.0, 15.4, 222.0, 15.4, 1.5, SILVER.2);
    // Open holes in rings, and closed keys between them.
    for x in [-150.0, -112.0, -74.0, 40.0, 78.0, 116.0] {
        p.line(x, 0.0, x, 15.0, 3.0, SILVER.1);
        p.stroke(ellipse(x, 0.0, 8.6, 8.6), 3.2, SILVER.1);
        p.stroke(ellipse(x, -0.8, 8.8, 8.8), 1.0, SILVER.2);
        p.circle(x, 0.0, 4.4, Ink::hex(0x020202));
    }
    for (x, r) in [(-178.0, 7.0), (-36.0, 8.0), (152.0, 10.0), (180.0, 10.5), (208.0, 11.0)] {
        p.cap(x, 0.0, r, SILVER);
    }
    for (x, y, len) in [(-186.0, -18.0, 58.0), (-90.0, -18.0, 46.0), (120.0, -19.0, 70.0), (138.0, -25.0, 74.0)] {
        lever(p, x, y, len, SILVER);
    }
}

pub fn bass_clarinet(p: &mut Pen) {
    p.tube("M 268 0 C 330 0 366 -4 362 -34", 25.0, SILVER);
    p.to(361.0, -30.0, 1.0, -96.0).lathe(&[(0.0, 13.0), (22.0, 17.0), (44.0, 38.0), (50.0, 41.0)], SILVER);
    p.tube("M -306 -46 C -282 -52 -276 0 -236 0", 11.0, SILVER);
    p.to(-306.0, -46.0, 1.0, -14.0).lathe(&[(-52.0, 2.5), (-16.0, 10.0), (0.0, 11.0)], BLACKWOOD);
    p.to(-320.0, -43.0, 1.0, -14.0).band(0.0, 11.0, 15.0, SILVER);
    p.lathe(&[(-240.0, 16.0), (272.0, 17.0)], BLACKWOOD);
    for x in [-238.0, -6.0, 6.0, 268.0] {
        p.band(x, 19.0, 7.0, SILVER);
    }
    keys(p, -196.0, -26.0, 5, 12.0, SILVER);
    keys(p, 34.0, 256.0, 6, 14.5, SILVER);
    for (x, y, len) in [(-216.0, -20.0, 60.0), (-130.0, -21.0, 80.0), (30.0, -23.0, 90.0), (120.0, -29.0, 96.0)] {
        lever(p, x, y, len, SILVER);
    }
}

pub fn bassoon(p: &mut Pen) {
    // The long joint with the bell goes back beside the one that is blown into.
    p.to(0.0, -21.0, 1.0, 0.0).lathe(&[(-338.0, 17.0), (-322.0, 15.0), (-290.0, 19.0), (-250.0, 14.0), (300.0, 16.0)], MAROON);
    p.to(0.0, -21.0, 1.0, 0.0).band(-335.0, 18.0, 9.0, IVORY);
    p.tube("M -268 62 C -300 40 -250 12 -196 14", 5.0, SILVER);
    p.to(-271.0, 63.5, 1.0, -34.0).lathe(&[(-34.0, 6.5), (-12.0, 4.0), (0.0, 3.2)], IVORY);
    p.to(0.0, 14.0, 1.0, 0.0).lathe(&[(-200.0, 11.0), (-60.0, 13.0), (60.0, 15.0)], MAROON);
    // The boot joins both.
    p.shade(rounded(60.0, -42.0, 270.0, 78.0, 26.0), (0.0, -42.0), (0.0, 36.0), &[(0.0, MAROON.0), (0.25, MAROON.2.mix(MAROON.1, 0.35)), (0.5, MAROON.1), (0.65, MAROON.2.mix(MAROON.1, 0.6)), (1.0, MAROON.0)]);
    p.shade(rounded(306.0, -44.0, 30.0, 82.0, 14.0), (0.0, -44.0), (0.0, 38.0), &[(0.0, SILVER.0), (0.25, SILVER.2), (0.55, SILVER.1), (1.0, SILVER.0)]);
    p.shade(rounded(56.0, -43.0, 8.0, 80.0, 2.0), (0.0, -44.0), (0.0, 38.0), &[(0.0, SILVER.0), (0.25, SILVER.2), (0.55, SILVER.1), (1.0, SILVER.0)]);
    for (x, y, r) in [(-250.0, -21.0, 16.0), (-196.0, 14.0, 13.0), (-20.0, -21.0, 17.0)] {
        p.to(0.0, y, 1.0, 0.0).band(x, r, 6.0, SILVER);
    }
    for (x, y, r) in [(-210.0, -21.0, 9.0), (-150.0, -21.0, 10.0), (-84.0, -21.0, 11.0), (-140.0, 14.0, 6.0), (-104.0, 14.0, 6.0), (-68.0, 14.0, 6.0), (110.0, 12.0, 11.0), (150.0, -16.0, 12.0), (196.0, 12.0, 12.0), (240.0, -16.0, 13.0), (282.0, 10.0, 12.0)] {
        p.cap(x, y, r, SILVER);
    }
    for (x, y, len) in [(-196.0, -42.0, 90.0), (-60.0, -42.0, 96.0), (-170.0, 31.0, 80.0), (80.0, 40.0, 100.0), (130.0, -48.0, 110.0)] {
        lever(p, x, y, len, SILVER);
    }
}

pub fn contrabassoon(p: &mut Pen) {
    // Nearly five metres of tube, folded.
    p.tube("M 290 -40 C 346 -40 346 -4 290 -4", 17.0, SILVER);
    p.tube("M -270 -4 C -330 -4 -330 34 -270 34", 16.0, SILVER);
    p.tube("M -330 66 C -352 40 -338 34 -300 58 C -280 70 -250 64 -230 64", 5.0, SILVER);
    p.to(-331.0, 67.0, 1.0, -52.0).lathe(&[(-30.0, 7.0), (-12.0, 4.4), (0.0, 3.4)], IVORY);
    for (y, profile) in [
        (-40.0, [(-330.0, 25.0), (-300.0, 20.0), (292.0, 17.0)]),
        (-4.0, [(-272.0, 15.0), (0.0, 16.0), (292.0, 17.0)]),
        (32.0, [(-272.0, 14.0), (0.0, 15.0), (250.0, 15.0)]),
        (64.0, [(-234.0, 8.0), (0.0, 10.0), (250.0, 11.0)]),
    ] {
        p.to(0.0, y, 1.0, 0.0).lathe(&profile, MAROON);
    }
    p.tube("M 248 32 C 290 32 290 64 248 64", 12.0, SILVER);
    p.to(0.0, -40.0, 1.0, 0.0).band(-326.0, 26.0, 9.0, SILVER);
    for x in [-180.0, 40.0, 220.0] {
        p.shade(rounded(x, -60.0, 9.0, 136.0, 3.0), (x, 0.0), (x + 9.0, 0.0), &[(0.0, SILVER.1), (0.4, SILVER.2), (1.0, SILVER.0)]);
    }
    for (x, y, r) in [(-240.0, -4.0, 11.0), (-130.0, -40.0, 13.0), (-60.0, -4.0, 13.0), (-110.0, 32.0, 11.0), (-20.0, 32.0, 12.0), (90.0, -4.0, 13.0), (140.0, 32.0, 12.0), (180.0, -40.0, 14.0), (-60.0, 64.0, 8.0), (120.0, 64.0, 9.0)] {
        p.cap(x, y, r, SILVER);
    }
    for (x, y, len) in [(-160.0, 14.0, 96.0), (60.0, 50.0, 80.0), (60.0, -22.0, 90.0)] {
        lever(p, x, y, len, SILVER);
    }
}
