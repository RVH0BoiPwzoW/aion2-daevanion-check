//! Premultiplied BGRA board strokes. Unpainted pixels, including tile interiors,
//! are exactly alpha zero; no graphics-driver transparency support is needed.
use crate::model::Mark;

pub struct Cell {
    pub row: u32,
    pub col: u32,
    pub mark: Mark,
}
pub const CORRECT: [u8; 4] = [90, 235, 145, 255]; // RGBA
pub const EXTRA: [u8; 4] = [255, 70, 95, 255];
pub const NEED: [u8; 4] = [60, 210, 255, 255];

pub fn render(width: usize, height: usize, scale: f32, cells: &[Cell]) -> Vec<u8> {
    let mut pixels = vec![0; width * height * 4];
    let side = width.min(height) as f32;
    let pitch = side / 15.;
    let ox = (width as f32 - side) / 2.;
    let oy = (height as f32 - side) / 2.;
    let thickness = (2. * scale).round().max(1.) as i32;
    for cell in cells {
        if !(1..=15).contains(&cell.row) || !(1..=15).contains(&cell.col) {
            continue;
        }
        let cx = ox + (cell.col as f32 - 0.5) * pitch;
        let cy = oy + (cell.row as f32 - 0.5) * pitch;
        let half = pitch * 0.45;
        let (l, t, r, b) = (
            (cx - half).round() as i32,
            (cy - half).round() as i32,
            (cx + half).round() as i32,
            (cy + half).round() as i32,
        );
        let (color, stroke) = match cell.mark {
            Mark::Correct => (CORRECT, thickness),
            Mark::Extra => (EXTRA, thickness),
            Mark::Need => (NEED, thickness),
            _ => ([190, 200, 220, 35], 1),
        };
        let mut put = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                return;
            }
            let i = (y as usize * width + x as usize) * 4;
            let a = color[3] as u16;
            pixels[i..i + 4].copy_from_slice(&[
                (color[2] as u16 * a / 255) as u8,
                (color[1] as u16 * a / 255) as u8,
                (color[0] as u16 * a / 255) as u8,
                color[3],
            ]);
        };
        for x in l..=r {
            for delta in 0..stroke {
                put(x, t + delta);
                put(x, b - delta);
            }
        }
        for y in t + stroke..=b - stroke {
            for delta in 0..stroke {
                put(l + delta, y);
                put(r - delta, y);
            }
        }
        if matches!(cell.mark, Mark::Need | Mark::Extra) {
            let x = l + ((r - l) as f32 * 0.18) as i32;
            let y = t + ((b - t) as f32 * 0.18) as i32;
            let d = ((r - l) as f32 * 0.10).round().max(2.) as i32;
            for a in -d..=d {
                for b in 0..stroke {
                    if cell.mark == Mark::Need {
                        put(x + a, y + b);
                        put(x + b, y + a);
                    } else {
                        put(x + a, y + a + b);
                        put(x + a, y - a + b);
                    }
                }
            }
        }
    }
    pixels
}
