use crate::art::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Pixmap};

#[derive(Clone, Copy)]
struct Point {
    across: f32,
    depth: f32,
    up: f32,
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub zoom: f32,
    pub slide: f32,
}
impl Camera {
    pub const REST: Self = Self {
        zoom: 1.004,
        slide: 0.0,
    };
    #[inline]
    fn project(self, point: Point) -> (f32, f32) {
        let scale = self.zoom * 1320. / (1320. + point.depth * 0.69 - point.up * 0.42);
        (
            640. + point.across * scale + self.slide,
            534. - (point.depth * 0.71 + point.up * 0.83) * scale,
        )
    }
    #[inline]
    fn world(self, px: f32, py: f32) -> Point {
        let depth = (534. - py) * 1320. / (0.71 * 1320. - (534. - py) * 0.69);
        Point {
            across: (px - 640.) * (1. + depth * 0.69 / 1320.),
            depth,
            up: 0.,
        }
    }
}

pub struct Deck {
    faces: Vec<Pixmap>,
}
impl Deck {
    pub fn new(painter: &mut Painter) -> Self {
        let mut faces = Vec::with_capacity(53);
        for id in 0..=52 {
            let face = Pixmap::new(192, 258).unwrap();
            let (face, ()) = painter.with_surface(face, 1.0, (0., 0.), |painter| {
                let back = id == 52;
                painter.buffer.fill(Color::from_rgba8(253, 243, 221, 255));
                if back {
                    painter.rect(5., 5., 182., 248., 0x131e31, 255);
                    painter.rect(10., 10., 172., 238., 0xcda465, 255);
                    painter.rect(13., 13., 166., 232., 0x111c30, 255);
                    for row in 0..12 {
                        for column in 0..8 {
                            let cx = 25. + column as f32 * 20.;
                            let cy = 22. + row as f32 * 19.5;
                            painter.line(
                                &[
                                    (cx - 7., cy),
                                    (cx, cy - 8.),
                                    (cx + 7., cy),
                                    (cx, cy + 8.),
                                    (cx - 7., cy),
                                ],
                                2.,
                                GOLD,
                                56,
                            );
                        }
                    }
                    painter.oval(96., 129., 57., 57., 0xc7a268, 255);
                    painter.oval(96., 129., 54., 54., 0x161e2e, 255);
                    painter.emblem(96., 129., 45., GOLD);
                } else {
                    let value = id % 13;
                    let suit = id / 13;
                    let ink = if suit == 1 || suit == 2 {
                        0xb01d29
                    } else {
                        0x161721
                    };
                    painter.fade(0, 0, 192, 258, 0xfffef9, 165, 0, false);
                    painter.fade(0, 165, 192, 93, 0xb18a55, 0, 36, false);
                    let label = [
                        "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A",
                    ][value];
                    let pip = ["♠", "♥", "♦", "♣"][suit];
                    painter.letters(13, 100, label, if value == 8 { 85 } else { 106 }, ink, true);
                    painter.mid(118, 218, pip, 121, ink);
                    painter.mid(33, 154, pip, 39, ink);
                }
            });
            faces.push(face);
        }
        Self { faces }
    }

    pub fn card(
        &self,
        canvas: &mut Painter,
        camera: Camera,
        id: u8,
        px: f32,
        py: f32,
        width: f32,
        height: f32,
        angle: f32,
        turn: f32,
        lift: f32,
        marked: bool,
    ) {
        let anchor = camera.world(px, py);
        let size = 1. + anchor.depth * 0.69 / 1320.;
        let rotation = turn.clamp(0., 1.) * PI;
        let side = rotation.cos().abs().max(0.016);
        let raise = rotation.sin() * width * 0.46;
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let rot_sin = rotation.sin() * if turn < 0.5 { 1. } else { -1. };
        let s = canvas.scale();
        let (ox, oy) = canvas.offset();
        let corner = |across: f32, away: f32| {
            let wide = across * width * size;
            let deep = away * height * size / 0.71;
            let (x, y) = camera.project(Point {
                across: anchor.across + wide * side * cos_a - deep * sin_a,
                depth: anchor.depth + deep * cos_a + wide * side * sin_a,
                up: lift + raise + wide * rot_sin,
            });
            (x * s + ox, y * s + oy)
        };
        let points = [
            corner(-0.5, 0.5),
            corner(0.5, 0.5),
            corner(0.5, -0.5),
            corner(-0.5, -0.5),
        ];
        let texture = &self.faces[if turn < 0.5 { 52 } else { id as usize }];
        let light = 0.78 + side * 0.22;
        project_texture(&mut canvas.buffer, texture, points, corner(0., 0.), light, marked, s);
    }
}

#[inline(always)]
fn rounded_edge(north: f32, east: f32, south: f32, west: f32, radius: f32) -> f32 {
    let side = east.min(west);
    let end = north.min(south);
    if side >= radius || end >= radius {
        side.min(end)
    } else {
        let dx = radius - side;
        let dy = radius - end;
        radius - (dx * dx + dy * dy).sqrt()
    }
}

fn project_texture(
    target: &mut Pixmap,
    texture: &Pixmap,
    quad: [(f32, f32); 4],
    center: (f32, f32),
    light: f32,
    marked: bool,
    scale: f32,
) {
    let margin_low = 2. * scale;
    let margin_high = 13. * scale;
    let bounds = |values: [f32; 4], limit: u32| {
        let low = values[0].min(values[1]).min(values[2]).min(values[3]);
        let high = values[0].max(values[1]).max(values[2]).max(values[3]);
        (low - margin_low).max(0.) as usize..(high + margin_high).ceil().min(limit as f32) as usize
    };
    let columns = bounds([quad[0].0, quad[1].0, quad[2].0, quad[3].0], target.width());
    let rows = bounds([quad[0].1, quad[1].1, quad[2].1, quad[3].1], target.height());
    if columns.is_empty() || rows.is_empty() {
        return;
    }
    let normals: [(f32, f32, f32); 4] = std::array::from_fn(|index| {
        let start = quad[index];
        let end = quad[(index + 1) % 4];
        let across = start.1 - end.1;
        let down = end.0 - start.0;
        let distance = (center.0 - start.0) * across + (center.1 - start.1) * down;
        let factor = distance.signum() / across.hypot(down).max(0.001);
        (across * factor, down * factor, distance * factor)
    });
    let [(n0x, n0y, top), (n1x, n1y, right), (n2x, n2y, bottom), (n3x, n3y, left)] = normals;
    if left.min(right).min(top).min(bottom) < 0.05 * scale {
        return;
    }
    let horizontal = left / right;
    let vertical = top / bottom;
    let radius = (left + right).min(top + bottom) * 0.048;
    let width = texture.width() as usize;
    let height = texture.height() as usize;
    let width_f = width as f32;
    let height_f = height as f32;
    let max_x = (width - 1) as f32;
    let max_y = (height - 1) as f32;
    let max_tx = width - 2;
    let max_ty = height - 2;
    let src_stride = width * 4;
    let stride = target.width() as usize * 4;
    let source = texture.data();
    let output = target.data_mut();
    let reject = -12. * scale;
    let shadow_dx = 2.5 * scale;
    let shadow_dy = 5.0 * scale;
    let shadow_pad = 5.0 * scale;
    let shadow_inv = 1.0 / (10.0 * scale).max(0.001);
    let stock_dy = 2.3 * scale;
    let mark_width = 4.5 * scale;
    let edge_aa = 0.55;
    let edge_inv = 1.0 / 1.1;
    let sh0 = shadow_dx * n0x + shadow_dy * n0y;
    let sh1 = shadow_dx * n1x + shadow_dy * n1y;
    let sh2 = shadow_dx * n2x + shadow_dy * n2y;
    let sh3 = shadow_dx * n3x + shadow_dy * n3y;
    let st0 = stock_dy * n0y;
    let st1 = stock_dy * n1y;
    let st2 = stock_dy * n2y;
    let st3 = stock_dy * n3y;
    let c0 = columns.start;
    let c1 = columns.end;
    let start_across = c0 as f32 + 0.5 - center.0;
    for row in rows {
        let down = row as f32 + 0.5 - center.1;
        let mut north = n0x * start_across + (n0y * down + top);
        let mut east = n1x * start_across + (n1y * down + right);
        let mut south = n2x * start_across + (n2y * down + bottom);
        let mut west = n3x * start_across + (n3y * down + left);
        let row_base = row * stride;
        for column in c0..c1 {
            let inset = west.min(east).min(north.min(south));
            if inset >= reject {
                let dest = row_base + column * 4;
                let pixel = &mut output[dest..dest + 4];
                let fast_interior = inset >= radius && inset >= edge_aa && (!marked || inset >= mark_width);
                if fast_interior {
                    let pos_x = (west / (west + east * horizontal) * width_f - 0.5).clamp(0., max_x);
                    let tx = (pos_x as usize).min(max_tx);
                    let fx = pos_x - tx as f32;
                    let pos_y = (north / (north + south * vertical) * height_f - 0.5).clamp(0., max_y);
                    let ty = (pos_y as usize).min(max_ty);
                    let fy = pos_y - ty as f32;
                    let start = ty * src_stride + tx * 4;
                    let lower_start = start + src_stride;
                    for ch in 0..3 {
                        let s00 = source[start + ch] as f32;
                        let s10 = source[start + 4 + ch] as f32;
                        let s01 = source[lower_start + ch] as f32;
                        let s11 = source[lower_start + 4 + ch] as f32;
                        let upper = s00 + (s10 - s00) * fx;
                        let lower = s01 + (s11 - s01) * fx;
                        pixel[ch] = ((upper + (lower - upper) * fy) * light + 0.5) as u8;
                    }
                    pixel[3] = 255;
                } else {
                    let edge = rounded_edge(north, east, south, west, radius);
                    let blend = |pixel: &mut [u8], rgb: [f32; 3], alpha: f32| {
                        for channel in 0..3 {
                            let old = pixel[channel] as f32;
                            pixel[channel] = (old + (rgb[channel] - old) * alpha + 0.5) as u8;
                        }
                    };
                    let mut draw_face = true;
                    if edge < edge_aa {
                        let sh = rounded_edge(north - sh0, east - sh1, south - sh2, west - sh3, radius);
                        let shadow = smooth((sh + shadow_pad) * shadow_inv) * 0.46;
                        if shadow > 0. {
                            blend(pixel, [14., 3., 6.], shadow);
                        }
                        let st = rounded_edge(north - st0, east - st1, south - st2, west - st3, radius);
                        let stock = (st + 0.5).clamp(0., 1.);
                        if stock > 0. {
                            blend(pixel, [171., 146., 112.], stock);
                        }
                        if edge <= -edge_aa {
                            draw_face = false;
                        }
                    }
                    if draw_face {
                        let pos_x = (west / (west + east * horizontal) * width_f - 0.5).clamp(0., max_x);
                        let tx = (pos_x as usize).min(max_tx);
                        let fx = pos_x - tx as f32;
                        let pos_y = (north / (north + south * vertical) * height_f - 0.5).clamp(0., max_y);
                        let ty = (pos_y as usize).min(max_ty);
                        let fy = pos_y - ty as f32;
                        let start = ty * src_stride + tx * 4;
                        let lower_start = start + src_stride;
                        let mut color = [0f32; 3];
                        for ch in 0..3 {
                            let s00 = source[start + ch] as f32;
                            let s10 = source[start + 4 + ch] as f32;
                            let s01 = source[lower_start + ch] as f32;
                            let s11 = source[lower_start + 4 + ch] as f32;
                            let upper = s00 + (s10 - s00) * fx;
                            let lower = s01 + (s11 - s01) * fx;
                            color[ch] = (upper + (lower - upper) * fy) * light;
                        }
                        if marked && edge < mark_width {
                            let accent = ((mark_width - edge) / scale).min(1.);
                            for (channel, gold) in [255., 187., 59.].into_iter().enumerate() {
                                color[channel] += (gold - color[channel]) * accent;
                            }
                        }
                        blend(pixel, color, (edge * edge_inv + 0.5).clamp(0., 1.));
                        pixel[3] = 255;
                    }
                }
            }
            north += n0x;
            east += n1x;
            south += n2x;
            west += n3x;
        }
    }
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct ChipKey {
    px: u32,
    py: u32,
    radius: u32,
    count: u16,
    kind: u8,
    spin: u32,
}

struct ChipSprite {
    ox: i32,
    oy: i32,
    pixmap: Pixmap,
}

#[derive(Default)]
pub struct ChipCache {
    sprites: HashMap<ChipKey, ChipSprite>,
}

impl ChipCache {
    pub fn draw(
        &mut self,
        canvas: &mut Painter,
        camera: Camera,
        px: f32,
        py: f32,
        radius: f32,
        count: usize,
        kind: usize,
        lift: f32,
        spin: f32,
    ) {
        if count == 0 {
            return;
        }
        if lift != 0.0 || camera.zoom != Camera::REST.zoom || camera.slide != Camera::REST.slide {
            stack(canvas, camera, px, py, radius, count, kind, lift, spin);
            return;
        }
        let key = ChipKey {
            px: px.to_bits(),
            py: py.to_bits(),
            radius: radius.to_bits(),
            count: count as u16,
            kind: (kind % 4) as u8,
            spin: spin.to_bits(),
        };
        if let Some(sprite) = self.sprites.get(&key) {
            canvas.blit_pixmap(sprite.ox, sprite.oy, &sprite.pixmap);
            return;
        }
        if self.sprites.len() >= 128 {
            self.sprites.clear();
        }
        let sprite = render_chip_sprite(canvas, camera, px, py, radius, count, kind, spin);
        canvas.blit_pixmap(sprite.ox, sprite.oy, &sprite.pixmap);
        self.sprites.insert(key, sprite);
    }
}

fn render_chip_sprite(
    canvas: &mut Painter,
    camera: Camera,
    px: f32,
    py: f32,
    radius: f32,
    count: usize,
    kind: usize,
    spin: f32,
) -> ChipSprite {
    let base = camera.world(px, py);
    let size = 1. + base.depth * 0.69 / 1320.;
    let r = radius * size;
    let thickness = r * 0.21;
    let height = thickness * count as f32;
    let (cx, cy) = camera.project(base);
    let (_, top_y) = camera.project(Point {
        across: base.across,
        depth: base.depth + r * 0.61,
        up: height,
    });
    let (left_x, _) = camera.project(Point {
        across: base.across - r,
        depth: base.depth,
        up: height,
    });
    let (right_x, _) = camera.project(Point {
        across: base.across + r,
        depth: base.depth,
        up: height,
    });
    let s = canvas.scale();
    let pad = 6.0 * s;
    let min_x = (left_x.min(cx - radius * 1.25) * s - pad).floor() as i32;
    let max_x = (right_x.max(cx + 6. + radius * 1.25) * s + pad).ceil() as i32;
    let min_y = (top_y.min(cy - radius * 0.55) * s - pad).floor() as i32;
    let max_y = ((cy + 7. + radius * 0.52) * s + pad).ceil() as i32;
    let w = (max_x - min_x).max(1) as u32;
    let h = (max_y - min_y).max(1) as u32;
    let surface = Pixmap::new(w, h).unwrap();
    let (pixmap, ()) = canvas.with_surface(surface, s, (-min_x as f32, -min_y as f32), |painter| {
        stack(painter, camera, px, py, radius, count, kind, 0., spin);
    });
    ChipSprite {
        ox: min_x,
        oy: min_y,
        pixmap,
    }
}

pub fn stack(
    canvas: &mut Painter,
    camera: Camera,
    px: f32,
    py: f32,
    radius: f32,
    count: usize,
    kind: usize,
    lift: f32,
    spin: f32,
) {
    if count == 0 {
        return;
    }
    let base = camera.world(px, py);
    let size = 1. + base.depth * 0.69 / 1320.;
    let radius = radius * size;
    let thickness = radius * 0.21;
    let body = [0xb13434, 0xead5ac, 0x232531, 0x326775][kind % 4];
    let inset = [0xf5d9aa, 0x91522e, 0xf5ba66, 0xeed8a2][kind % 4];
    let point = |angle: f32, level: f32, scale: f32| {
        camera.project(Point {
            across: base.across + angle.cos() * radius * scale,
            depth: base.depth + angle.sin() * radius * scale * 0.61,
            up: level + lift,
        })
    };
    let mut ring_cos = [0.0f32; 33];
    let mut ring_sin = [0.0f32; 33];
    for step in 0..=32 {
        let angle = TAU * step as f32 / 32.;
        ring_cos[step] = angle.cos();
        ring_sin[step] = angle.sin();
    }
    let ring_point = |step: usize, level: f32, scale: f32| {
        camera.project(Point {
            across: base.across + ring_cos[step] * radius * scale,
            depth: base.depth + ring_sin[step] * radius * scale * 0.61,
            up: level + lift,
        })
    };
    let (cx, cy) = camera.project(base);
    canvas.oval(cx + 6., cy + 7., radius * 1.20 / size, radius * 0.46 / size, 0x070104, 103);
    canvas.oval(cx + 3., cy + 3., radius * 1.07 / size, radius * 0.40 / size, 0x000000, 145);
    let side_count = 32;
    let height = thickness * count as f32;
    let mut wall = [(0.0f32, 0.0f32); 34];
    for i in 0..=16 {
        wall[i] = ring_point(16 + i, 0., 1.);
        wall[17 + i] = ring_point(32 - i, height, 1.);
    }
    canvas.polygon(&wall, shade(body, 0.56), 255);
    let mut lighting_table = [0.0f32; 16];
    let mut mid_angles = [0.0f32; 16];
    for seg in 0..16 {
        let first = TAU * (16 + seg) as f32 / side_count as f32;
        let angle = first + TAU / (2. * side_count as f32);
        mid_angles[seg] = angle;
        lighting_table[seg] = 0.44 + 0.40 * (angle - 4.1).cos() + 0.23 * (angle - 4.0).cos().powi(18);
    }
    let mut prev_rim = [(0.0f32, 0.0f32); 17];
    let mut next_rim = [(0.0f32, 0.0f32); 17];
    for i in 0..=16 {
        prev_rim[i] = ring_point(16 + i, 0., 1.);
    }
    for layer in 0..count {
        let top = thickness * (layer + 1) as f32;
        for i in 0..=16 {
            next_rim[i] = ring_point(16 + i, top, 1.);
        }
        let phase = spin + layer as f32 * 0.24;
        for seg in 0..16 {
            let color = if ((mid_angles[seg] + phase) * 6.).cos() > 0.74 {
                inset
            } else {
                body
            };
            canvas.polygon(
                &[prev_rim[seg], prev_rim[seg + 1], next_rim[seg + 1], next_rim[seg]],
                shade(color, lighting_table[seg]),
                255,
            );
        }
        canvas.line(&next_rim, 1., 0x12070b, 204);
        canvas.line(&next_rim[2..9], 0.65, LIGHT, 66);
        prev_rim = next_rim;
    }
    let mut disc_pts = [(0.0f32, 0.0f32); 32];
    for step in 0..32 {
        disc_pts[step] = ring_point(step, height, 1.);
    }
    canvas.polygon(&disc_pts, shade(body, 1.12), 255);
    for section in 0..6 {
        let angle = TAU * section as f32 / 6. + spin + (count - 1) as f32 * 0.24;
        canvas.polygon(
            &[
                point(angle - 0.105, height, 0.68),
                point(angle + 0.105, height, 0.68),
                point(angle + 0.13, height, 1.),
                point(angle - 0.13, height, 1.),
            ],
            inset,
            255,
        );
    }
    for step in 0..32 {
        disc_pts[step] = ring_point(step, height, 0.70);
    }
    canvas.polygon(&disc_pts, inset, 255);
    for step in 0..32 {
        disc_pts[step] = ring_point(step, height, 0.65);
    }
    canvas.polygon(&disc_pts, shade(body, 0.87), 255);
    canvas.line(
        &[
            point(3.1, height, 0.39),
            point(1.9, height, 0.39),
            point(4.67, height, 0.07),
            point(0.66, height, 0.30),
            point(0., height, 0.43),
        ],
        1.5,
        inset,
        255,
    );
    let mut gloss = [(0.0f32, 0.0f32); 12];
    for i in 0..12 {
        gloss[i] = ring_point(5 + i, height, 0.97);
    }
    canvas.line(&gloss, 1.4, LIGHT, 190);
}
