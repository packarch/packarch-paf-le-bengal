//! Outils de dessin communs aux deux jeux : camera, sprites de l'atlas,
//! degrades, ombres, decor (ciel, nuages, collines, sol) et petits elements
//! d'interface.

use crate::atlas;
use macroquad::miniquad::{FilterMode as MqFilter, MipmapFilterMode};
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// Encre des contours (la meme que dans les sprites).
pub const INK: Color = Color::new(0.114, 0.082, 0.098, 1.0);

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn darker(c: Color, f: f32) -> Color {
    Color::new(c.r * f, c.g * f, c.b * f, c.a)
}

pub fn blood(shade: f32) -> Color {
    Color::new(0.55 + 0.3 * shade, 0.0, 0.02 + 0.04 * shade, 1.0)
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Pseudo-aleatoire deterministe (decor qui ne "saute" pas d'une image a l'autre).
pub fn hash(i: i64, salt: u64) -> f32 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x % 10_000) as f32 / 10_000.0
}

// ---------------------------------------------------------------------------
// Camera / transformation monde -> ecran
// ---------------------------------------------------------------------------

pub struct View {
    pub cam: Vec2,
    pub s: f32, // pixels par metre
    pub ground_sy: f32,
    pub anchor_x: f32,
    pub shake: Vec2,
    pub zoom: f32, // multiplicateur temporaire (effet de "punch" a l'impact)
}

impl View {
    pub fn p(&self, w: Vec2) -> Vec2 {
        let s = self.s * self.zoom;
        vec2(
            self.anchor_x + (w.x - self.cam.x) * s + self.shake.x,
            self.ground_sy - (w.y - self.cam.y) * s + self.shake.y,
        )
    }
    pub fn l(&self, m: f32) -> f32 {
        (m * self.s * self.zoom).max(1.0)
    }
}

// ---------------------------------------------------------------------------
// Geometrie brute (couleur par sommet : c'est ce qui permet les degrades)
// ---------------------------------------------------------------------------

fn raw(verts: &[Vertex], idx: &[u16], tex: Option<&Texture2D>) {
    let gl = unsafe { get_internal_gl() }.quad_gl;
    gl.texture(tex);
    gl.draw_mode(DrawMode::Triangles);
    gl.geometry(verts, idx);
}

fn vx(p: Vec2, c: Color) -> Vertex {
    Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c)
}

/// Quadrilatere a quatre couleurs (sommets dans l'ordre du contour).
pub fn quad4(p: [Vec2; 4], c: [Color; 4]) {
    let v = [vx(p[0], c[0]), vx(p[1], c[1]), vx(p[2], c[2]), vx(p[3], c[3])];
    raw(&v, &[0, 1, 2, 0, 2, 3], None);
}

/// Rectangle en degrade vertical (coordonnees ecran).
pub fn vgrad(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
    quad4(
        [vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h)],
        [top, top, bottom, bottom],
    );
}

/// Halo : ellipse en degrade radial, du centre vers le bord (coordonnees ecran).
pub fn glow(c: Vec2, rx: f32, ry: f32, inner: Color, outer: Color) {
    const N: usize = 32;
    let mut v = Vec::with_capacity(N + 2);
    let mut idx = Vec::with_capacity(N * 3);
    v.push(vx(c, inner));
    for i in 0..=N {
        let t = i as f32 / N as f32 * TAU;
        v.push(vx(c + vec2(rx * t.cos(), ry * t.sin()), outer));
    }
    for i in 0..N as u16 {
        idx.extend_from_slice(&[0, i + 1, i + 2]);
    }
    raw(&v, &idx, None);
}

/// Halo en coordonnees monde (rayons en metres).
pub fn glow_w(v: &View, c: Vec2, rx: f32, ry: f32, inner: Color, outer: Color) {
    glow(v.p(c), v.l(rx), v.l(ry), inner, outer);
}

/// Anneau en degrade entre deux ellipses (onde de choc, atmosphere, vignette).
pub fn ring(c: Vec2, r0: Vec2, r1: Vec2, c0: Color, c1: Color) {
    const N: usize = 48;
    let mut v = Vec::with_capacity(2 * N + 2);
    let mut idx = Vec::with_capacity(N * 6);
    for i in 0..=N {
        let t = i as f32 / N as f32 * TAU;
        let d = vec2(t.cos(), t.sin());
        v.push(vx(c + d * r0, c0));
        v.push(vx(c + d * r1, c1));
    }
    for i in 0..N as u16 {
        let k = i * 2;
        idx.extend_from_slice(&[k, k + 1, k + 3, k, k + 3, k + 2]);
    }
    raw(&v, &idx, None);
}

/// Ombre portee au sol (douce), centree en `x`.
pub fn shadow(v: &View, x: f32, half_w: f32, alpha: f32) {
    if alpha <= 0.01 || half_w <= 0.0 {
        return;
    }
    let c = v.p(vec2(x, -0.035));
    let rx = v.l(half_w);
    let ry = (rx * 0.13).max(1.5);
    glow(c, rx, ry, Color::new(0.03, 0.06, 0.02, alpha), Color::new(0.03, 0.06, 0.02, 0.0));
}

/// Assombrit doucement les coins de l'ecran.
pub fn vignette(alpha: f32) {
    let (w, h) = (screen_width(), screen_height());
    let c = vec2(w * 0.5, h * 0.5);
    ring(
        c,
        vec2(w * 0.5, h * 0.5) * 0.85,
        vec2(w * 0.5, h * 0.5) * 1.6,
        Color::new(0.0, 0.0, 0.05, 0.0),
        Color::new(0.0, 0.0, 0.05, alpha),
    );
}

// ---------------------------------------------------------------------------
// Formes simples en coordonnees monde
// ---------------------------------------------------------------------------

pub fn ellipse(v: &View, c: Vec2, rx: f32, ry: f32, ang: f32, col: Color) {
    let n = ((v.l(rx.max(ry)) * 0.8) as usize).clamp(14, 48);
    let rot = Vec2::from_angle(ang);
    let center = v.p(c);
    let pt = |i: usize| {
        let t = i as f32 / n as f32 * TAU;
        v.p(c + rot.rotate(vec2(rx * t.cos(), ry * t.sin())))
    };
    let mut prev = pt(0);
    for i in 1..=n {
        let cur = pt(i);
        draw_triangle(center, prev, cur, col);
        prev = cur;
    }
}

pub fn seg(v: &View, a: Vec2, b: Vec2, th: f32, col: Color) {
    let (pa, pb) = (v.p(a), v.p(b));
    let t = v.l(th);
    draw_line(pa.x, pa.y, pb.x, pb.y, t, col);
    draw_circle(pa.x, pa.y, t * 0.5, col);
    draw_circle(pb.x, pb.y, t * 0.5, col);
}

pub fn tri(v: &View, a: Vec2, b: Vec2, c: Vec2, col: Color) {
    draw_triangle(v.p(a), v.p(b), v.p(c), col);
}

pub fn quad(v: &View, a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color) {
    tri(v, a, b, c, col);
    tri(v, a, c, d, col);
}

/// Ruban souple (queue, tuyau, fil) : largeur de `w0` a `w1`, contour d'encre
/// de `ink` metres, couleur choisie par troncon.
pub fn ribbon(v: &View, pts: &[Vec2], w0: f32, w1: f32, ink: f32, col: impl Fn(usize) -> Color) {
    if pts.len() < 2 {
        return;
    }
    let n = pts.len() - 1;
    let w = |i: usize| w0 + (w1 - w0) * i as f32 / n as f32;
    if ink > 0.0 {
        for i in 0..n {
            seg(v, pts[i], pts[i + 1], w(i) + 2.0 * ink, INK);
        }
    }
    for i in 0..n {
        seg(v, pts[i], pts[i + 1], w(i), col(i));
    }
}

/// Goutte de sang, etiree dans le sens de son mouvement.
pub fn blood_drop(v: &View, pos: Vec2, vel: Vec2, size: f32, shade: f32) {
    let sp = v.p(pos);
    let r = v.l(size).max(1.5);
    let col = blood(shade);
    let sv = vec2(vel.x, -vel.y);
    let speed = sv.length();
    if speed > 0.5 && r >= 1.8 {
        let d = sv / speed;
        let len = (speed * 0.02 * v.s * v.zoom).min(r * 4.5);
        let n = d.perp() * r;
        draw_triangle(sp - d * (r + len), sp + n, sp - n, col);
    }
    draw_circle(sp.x, sp.y, r, col);
    if r > 3.0 {
        draw_circle(sp.x - r * 0.3, sp.y - r * 0.3, r * 0.3, Color::new(1.0, 0.55, 0.5, 0.45));
    }
}

/// Bouffee douce (poussiere, fumee, feu) : disque qui s'estompe vers le bord.
pub fn puff(v: &View, pos: Vec2, r: f32, col: Color) {
    let c = v.p(pos);
    let rr = v.l(r);
    glow(c, rr, rr, col, with_alpha(col, 0.0));
}

// ---------------------------------------------------------------------------
// Sprites
// ---------------------------------------------------------------------------

/// Une piece de l'atlas : rectangle (px), pivot (px, dans le rectangle) et
/// echelle du dessin (px par metre).
#[derive(Clone, Copy)]
pub struct Sprite {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub px: f32,
    pub py: f32,
    pub ppm: f32,
}

pub const ONE: Vec2 = Vec2::ONE;
/// Miroir horizontal.
pub const FLIP: Vec2 = Vec2::new(-1.0, 1.0);

/// L'atlas de sprites (embarque dans le binaire).
pub struct Art {
    tex: Texture2D,
}

impl Art {
    pub fn load() -> Self {
        let tex = Texture2D::from_file_with_format(include_bytes!("../assets/atlas.png"), Some(ImageFormat::Png));
        // mipmaps : les sprites restent nets et stables meme vus de tres loin
        let gl = unsafe { get_internal_gl() };
        let id = tex.raw_miniquad_id();
        gl.quad_context.texture_generate_mipmaps(id);
        gl.quad_context.texture_set_min_filter(id, MqFilter::Linear, MipmapFilterMode::Linear);
        gl.quad_context.texture_set_mag_filter(id, MqFilter::Linear);
        Self { tex }
    }

    /// `f` place a l'ecran un point donne en pixels du sprite, par rapport au pivot (y vers le bas).
    fn blit(&self, sp: Sprite, f: impl Fn(Vec2) -> Vec2, tint: Color) {
        let corner = |cx: f32, cy: f32| {
            let mut v = vx(f(vec2(cx - sp.px, cy - sp.py)), tint);
            v.uv = vec2((sp.x + cx) / atlas::ATLAS_W, (sp.y + cy) / atlas::ATLAS_H);
            v
        };
        let v = [corner(0.0, 0.0), corner(sp.w, 0.0), corner(sp.w, sp.h), corner(0.0, sp.h)];
        raw(&v, &[0, 1, 2, 0, 2, 3], Some(&self.tex));
    }

    /// Dessine une piece dans le monde : pivot en `pos`, tournee de `ang`
    /// (radians, sens trigonometrique), a l'echelle `scale` (negative = miroir).
    pub fn draw(&self, v: &View, sp: Sprite, pos: Vec2, ang: f32, scale: Vec2, tint: Color) {
        let rot = Vec2::from_angle(ang);
        let k = 1.0 / sp.ppm;
        self.blit(sp, |d| v.p(pos + rot.rotate(vec2(d.x * k * scale.x, -d.y * k * scale.y))), tint);
    }

    /// Dessine une piece a l'ecran : pivot en `pos` (px), `size` px d'ecran par px de sprite.
    pub fn draw_px(&self, sp: Sprite, pos: Vec2, size: f32, flip: bool, tint: Color) {
        let sx = if flip { -size } else { size };
        self.blit(sp, |d| pos + vec2(d.x * sx, d.y * size), tint);
    }
}

// ---------------------------------------------------------------------------
// Decor
// ---------------------------------------------------------------------------

/// Ciel en degrade a trois tons (haut, milieu a `mid_y` de la hauteur, bas).
pub fn sky(top: Color, mid: Color, bottom: Color, mid_y: f32) {
    let (w, h) = (screen_width(), screen_height());
    vgrad(0.0, 0.0, w, h * mid_y, top, mid);
    vgrad(0.0, h * mid_y, w, h * (1.0 - mid_y) + 1.0, mid, bottom);
}

/// Soleil : halo, rayons qui tournent lentement, disque.
pub fn sun(c: Vec2, r: f32, time: f32) {
    glow(c, r * 5.5, r * 5.5, Color::new(1.0, 0.97, 0.75, 0.38), Color::new(1.0, 0.95, 0.7, 0.0));
    let rays = 12;
    for i in 0..rays {
        let a = i as f32 / rays as f32 * TAU + time * 0.05;
        let (d, n) = (Vec2::from_angle(a), Vec2::from_angle(a).perp());
        let len = r * (2.6 + 0.9 * ((i % 2) as f32));
        quad4(
            [c + n * r * 0.22, c + d * len + n * r * 0.5, c + d * len - n * r * 0.5, c - n * r * 0.22],
            [
                Color::new(1.0, 0.98, 0.8, 0.22),
                Color::new(1.0, 0.98, 0.8, 0.0),
                Color::new(1.0, 0.98, 0.8, 0.0),
                Color::new(1.0, 0.98, 0.8, 0.22),
            ],
        );
    }
    glow(c, r * 1.25, r * 1.25, Color::new(1.0, 0.98, 0.8, 0.9), Color::new(1.0, 0.92, 0.6, 0.0));
    draw_poly(c.x, c.y, 48, r, 0.0, Color::new(1.0, 0.93, 0.62, 1.0));
    glow(c - vec2(r * 0.15, r * 0.15), r * 0.95, r * 0.95, Color::new(1.0, 1.0, 0.92, 1.0), Color::new(1.0, 0.95, 0.7, 0.0));
}

/// Banc de nuages qui defile de `scroll` px, entre `y0` et `y0 + spread`.
pub fn clouds(art: &Art, scroll: f32, y0: f32, spread: f32, size: f32, alpha: f32, seed: u64, n: i64) {
    let margin = 280.0 * size;
    let span = screen_width() + 2.0 * margin;
    let kinds = [atlas::CLOUD_A, atlas::CLOUD_B, atlas::CLOUD_C];
    for i in 0..n {
        let x = ((i as f32 + hash(i, seed) * 0.8) * span / n as f32 - scroll).rem_euclid(span) - margin;
        let y = y0 + hash(i, seed + 1) * spread;
        let s = size * (0.65 + 0.7 * hash(i, seed + 2));
        let sp = kinds[(hash(i, seed + 3) * 3.0) as usize % 3];
        art.draw_px(sp, vec2(x, y), s, hash(i, seed + 4) < 0.5, Color::new(1.0, 1.0, 1.0, alpha));
    }
}

/// Une rangee de collines en parallaxe.
pub struct Hills {
    pub scroll: f32, // defilement horizontal (px)
    pub y0: f32,     // ligne de base a l'ecran
    pub base: f32,   // hauteur moyenne (px)
    pub amp: f32,    // relief (px)
    pub stretch: f32,
    pub seed: f32,
    pub top: Color,
    pub bottom: Color,
}

impl Hills {
    /// Hauteur de la colline (px) au point `wx` de son propre defilement.
    pub fn height(&self, wx: f32) -> f32 {
        let x = wx / self.stretch;
        self.base
            + self.amp
                * (0.55 * (x * 0.004 + self.seed).sin()
                    + 0.3 * (x * 0.011 + 1.3 + self.seed * 2.0).sin()
                    + 0.15 * (x * 0.027 + self.seed * 3.0).sin())
    }

    pub fn draw(&self) {
        let (w, h) = (screen_width(), screen_height());
        if self.y0 - self.base - self.amp > h {
            return;
        }
        let cols = 160usize;
        let step = w / cols as f32;
        let depth = self.base * 0.9 + 40.0;
        let mut v = Vec::with_capacity((cols + 1) * 3);
        let mut idx = Vec::with_capacity(cols * 12);
        for i in 0..=cols {
            let x = i as f32 * step;
            let y = self.y0 - self.height(x + self.scroll);
            v.push(vx(vec2(x, y), self.top));
            v.push(vx(vec2(x, y + depth), self.bottom));
            v.push(vx(vec2(x, (y + depth).max(h) + 2.0), self.bottom));
        }
        for i in 0..cols as u16 {
            let k = i * 3;
            idx.extend_from_slice(&[k, k + 3, k + 4, k, k + 4, k + 1, k + 1, k + 4, k + 5, k + 1, k + 5, k + 2]);
        }
        raw(&v, &idx, None);
    }

    /// Arbres et buissons plantes sur la crete.
    pub fn trees(&self, art: &Art, spacing: f32, size: f32, density: f32, tint: Color, seed: u64) {
        let (w, h) = (screen_width(), screen_height());
        if self.y0 - self.base - self.amp - 120.0 * size > h {
            return;
        }
        let kinds = [atlas::TREE, atlas::PINE, atlas::TREE, atlas::BUSH];
        let i0 = (self.scroll / spacing).floor() as i64 - 1;
        let n = (w / spacing) as i64 + 3;
        for i in i0..i0 + n {
            if hash(i, seed) > density {
                continue;
            }
            let wx = (i as f32 + hash(i, seed + 1) * 0.7) * spacing;
            let y = self.y0 - self.height(wx) + 5.0 * size;
            let sp = kinds[(hash(i, seed + 2) * 4.0) as usize % 4];
            let s = size * (0.7 + 0.6 * hash(i, seed + 3));
            art.draw_px(sp, vec2(wx - self.scroll, y), s, hash(i, seed + 4) < 0.5, tint);
        }
    }
}

/// Le terrain : pelouse en degrade, bandes tondues, lisere d'herbe et fleurs.
pub fn ground(art: &Art, v: &View) {
    let (w, h) = (screen_width(), screen_height());
    let gy = v.p(Vec2::ZERO).y;
    if gy > h + 30.0 {
        return;
    }
    let s = v.s * v.zoom;
    vgrad(
        0.0,
        gy,
        w,
        h - gy + 30.0,
        Color::new(0.40, 0.63, 0.25, 1.0),
        Color::new(0.20, 0.36, 0.15, 1.0),
    );
    let left = v.cam.x - (v.anchor_x + v.shake.x) / s;
    let right = left + w / s;

    // bandes tondues (elles donnent la sensation de vitesse)
    let band = if s > 30.0 { 2.5 } else { 10.0 };
    let depth = h - gy + 30.0;
    let mut i = (left / band).floor() as i64 - 1;
    while (i as f32) * band < right + depth / s {
        if i.rem_euclid(2) == 0 {
            let x0 = v.p(vec2(i as f32 * band, 0.0)).x;
            let x1 = x0 + band * s;
            let skew = depth * 0.35;
            let (c0, c1) = (Color::new(1.0, 1.0, 0.8, 0.07), Color::new(1.0, 1.0, 0.8, 0.02));
            quad4(
                [vec2(x0, gy), vec2(x1, gy), vec2(x1 - skew, gy + depth), vec2(x0 - skew, gy + depth)],
                [c0, c0, c1, c1],
            );
        }
        i += 1;
    }
    // lisere clair et ombre juste dessous
    vgrad(0.0, gy, w, 5.0, Color::new(0.62, 0.86, 0.38, 1.0), Color::new(0.5, 0.75, 0.3, 1.0));
    vgrad(0.0, gy + 5.0, w, 14.0, Color::new(0.1, 0.22, 0.08, 0.35), Color::new(0.1, 0.22, 0.08, 0.0));

    // touffes d'herbe et fleurs, plantees dans le monde
    let a = ((s - 20.0) / 18.0).clamp(0.0, 1.0);
    if a > 0.0 {
        let spacing = 0.42;
        let tint = Color::new(1.0, 1.0, 1.0, a);
        let mut i = (left / spacing).floor() as i64 - 1;
        while (i as f32) * spacing < right + 0.5 {
            let x = (i as f32 + hash(i, 50) * 0.7) * spacing;
            let k = hash(i, 51);
            let flip = if hash(i, 52) < 0.5 { FLIP } else { ONE };
            let sc = 0.7 + 0.8 * hash(i, 53);
            let sp = if k < 0.07 {
                atlas::FLOWER_A
            } else if k < 0.12 {
                atlas::FLOWER_B
            } else if k < 0.17 {
                atlas::FLOWER_C
            } else if k < 0.6 {
                atlas::GRASS_A
            } else {
                atlas::GRASS_B
            };
            art.draw(v, sp, vec2(x, 0.0), 0.0, flip * sc, tint);
            i += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Eclaboussures sur l'ecran
// ---------------------------------------------------------------------------

pub struct Splat {
    pub pos: Vec2,
    pub r: f32,
    pub life: f32,
    pub max_life: f32,
    pub drip: f32,
    pub drip_speed: f32,
    pub seed: f32,
    pub sats: [(Vec2, f32); 5],
}

impl Splat {
    pub fn new() -> Self {
        use macroquad::rand::gen_range;
        let r = gen_range(14.0, 48.0);
        let mut sats = [(Vec2::ZERO, 0.0); 5];
        for s in sats.iter_mut() {
            let a = gen_range(0.0, TAU);
            let d = r * gen_range(0.9, 1.9);
            *s = (Vec2::from_angle(a) * d, r * gen_range(0.08, 0.3));
        }
        let life = gen_range(2.5, 4.5);
        Splat {
            pos: vec2(gen_range(0.0, screen_width()), gen_range(0.0, screen_height() * 0.8)),
            r,
            life,
            max_life: life,
            drip: 0.0,
            drip_speed: gen_range(8.0, 35.0),
            seed: gen_range(0.0, 100.0),
            sats,
        }
    }

    pub fn draw(&self) {
        let a = (self.life / self.max_life * 1.6).min(0.9);
        let dark = Color::new(0.36, 0.0, 0.02, a);
        let mid = Color::new(0.6, 0.02, 0.04, a);
        // coulures
        for (k, off) in [(0.0f32, 1.0f32), (-0.45, 0.55), (0.4, 0.35)].into_iter().enumerate() {
            let dw = self.r * (0.2 - 0.04 * k as f32);
            let x = self.pos.x + off.0 * self.r;
            let len = self.r * 0.6 + self.drip * off.1;
            let y0 = self.pos.y + self.r * 0.55;
            draw_rectangle(x - dw / 2.0, y0, dw, len - self.r * 0.55, dark);
            draw_circle(x, self.pos.y + len, dw * 0.75, dark);
        }
        // tache irreguliere, plus claire au centre
        const N: usize = 36;
        let mut v = Vec::with_capacity(N + 2);
        let mut idx = Vec::with_capacity(N * 3);
        v.push(vx(self.pos, mid));
        for i in 0..=N {
            let t = (i % N) as f32 / N as f32 * TAU;
            let k = 1.0 + 0.16 * (3.0 * t + self.seed).sin() + 0.1 * (7.0 * t + self.seed * 2.0).sin() + 0.06 * (13.0 * t).sin();
            v.push(vx(self.pos + Vec2::from_angle(t) * self.r * k, dark));
        }
        for i in 0..N as u16 {
            idx.extend_from_slice(&[0, i + 1, i + 2]);
        }
        raw(&v, &idx, None);
        for (off, r) in self.sats {
            draw_circle(self.pos.x + off.x, self.pos.y + off.y, r, dark);
        }
        // reflet humide
        glow(
            self.pos - vec2(self.r * 0.3, self.r * 0.35),
            self.r * 0.35,
            self.r * 0.2,
            Color::new(1.0, 0.7, 0.7, 0.4 * a),
            Color::new(1.0, 0.7, 0.7, 0.0),
        );
    }
}

impl Default for Splat {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Interface
// ---------------------------------------------------------------------------

pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    // un seul polygone : pas de recouvrement, donc pas de coins plus sombres en transparence
    const K: usize = 6;
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut v = Vec::with_capacity(4 * (K + 1) + 1);
    v.push(vx(vec2(x + w * 0.5, y + h * 0.5), c));
    let corners = [(x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r), (x + w - r, y + r)];
    for (q, (cx, cy)) in corners.into_iter().enumerate() {
        for k in 0..=K {
            let a = (q as f32 + k as f32 / K as f32) * TAU / 4.0;
            v.push(vx(vec2(cx + r * a.cos(), cy + r * a.sin()), c));
        }
    }
    let n = (v.len() - 1) as u16;
    let mut idx = Vec::with_capacity(n as usize * 3);
    for i in 0..n {
        idx.extend_from_slice(&[0, i + 1, (i + 1) % n + 1]);
    }
    raw(&v, &idx, None);
}

/// Panneau de l'interface : fond sombre arrondi, fin lisere clair.
pub fn panel(x: f32, y: f32, w: f32, h: f32) {
    round_rect(x - 1.5, y - 1.5, w + 3.0, h + 3.0, 11.5, Color::new(1.0, 1.0, 1.0, 0.16));
    round_rect(x, y, w, h, 10.0, Color::new(0.045, 0.07, 0.14, 0.82));
    vgrad(x + 10.0, y + 1.0, w - 20.0, h * 0.45, Color::new(1.0, 1.0, 1.0, 0.07), Color::new(1.0, 1.0, 1.0, 0.0));
}

/// Texte borde d'un contour (lisible sur n'importe quel fond).
pub fn text_ol(txt: &str, x: f32, y: f32, size: f32, col: Color, outline: Color, t: f32) {
    for (dx, dy) in [(-t, 0.0), (t, 0.0), (0.0, -t), (0.0, t), (-t, -t), (t, -t), (-t, t), (t, t), (t * 1.4, t * 1.6)] {
        draw_text(txt, x + dx, y + dy, size, outline);
    }
    draw_text(txt, x, y, size, col);
}

/// Texte centre en `cx`, avec contour.
pub fn text_center(txt: &str, cx: f32, y: f32, size: u16, col: Color, outline: Color, t: f32) {
    let tw = measure_text(txt, None, size, 1.0).width;
    text_ol(txt, cx - tw / 2.0, y, size as f32, col, outline, t);
}

/// Bulle de BD dont la pointe touche `anchor` (coordonnees ecran).
pub fn bubble(anchor: Vec2, text: &str, alpha: f32, lean: f32) {
    if alpha <= 0.0 {
        return;
    }
    let size = 28u16;
    let dim = measure_text(text, None, size, 1.0);
    let pad = 16.0;
    let bw = dim.width + pad * 2.0;
    let bh = 46.0;
    let bx = (anchor.x - bw * lean).clamp(8.0, screen_width() - bw - 8.0);
    let by = anchor.y - 24.0 - bh;
    let border = with_alpha(INK, alpha);
    let fill = Color::new(1.0, 1.0, 1.0, alpha);
    let tx = anchor.x.clamp(bx + 20.0, bx + bw - 20.0);

    round_rect(bx - 1.0, by + 2.0, bw + 6.0, bh + 6.0, 14.0, Color::new(0.0, 0.0, 0.0, 0.18 * alpha));
    round_rect(bx - 3.0, by - 3.0, bw + 6.0, bh + 6.0, 14.0, border);
    draw_triangle(vec2(tx - 14.0, by + bh), vec2(tx + 6.0, by + bh), anchor + vec2(0.0, 3.0), border);
    round_rect(bx, by, bw, bh, 11.0, fill);
    draw_triangle(vec2(tx - 10.0, by + bh - 2.0), vec2(tx + 3.0, by + bh - 2.0), anchor, fill);
    vgrad(bx + 10.0, by + bh * 0.55, bw - 20.0, bh * 0.45, Color::new(0.75, 0.8, 0.9, 0.0), Color::new(0.75, 0.8, 0.9, 0.35 * alpha));

    let ty = by + bh / 2.0 + dim.offset_y / 2.0;
    draw_text(text, bx + pad, ty, size as f32, border);
    draw_text(text, bx + pad + 1.0, ty, size as f32, border); // faux gras
}

/// Onomatopee facon BD ("PAF !") : etoile qui eclate, texte borde.
pub fn burst(c: Vec2, age: f32, txt: &str) {
    // apparition qui "pop" puis disparition
    let pop = if age < 0.08 { 0.6 + age / 0.08 * 0.6 } else { 1.2 - (age - 0.08) * 0.4 };
    let alpha = if age > 0.35 { 1.0 - (age - 0.35) / 0.15 } else { 1.0 };
    if alpha <= 0.0 {
        return;
    }
    let star = |r_out: f32, r_in: f32, center: Color, edge: Color, turn: f32| {
        const N: usize = 14;
        let mut v = Vec::with_capacity(N * 2 + 2);
        let mut idx = Vec::with_capacity(N * 6);
        v.push(vx(c, center));
        for i in 0..=N * 2 {
            let k = i % (N * 2);
            let ang = k as f32 / (N * 2) as f32 * TAU + 0.2 + turn;
            let wob = 1.0 + ((k * 7) % 5) as f32 * 0.06;
            let r = if k % 2 == 0 { r_out * wob } else { r_in };
            v.push(vx(c + Vec2::from_angle(ang) * r * pop, edge));
        }
        for i in 0..(N * 2) as u16 {
            idx.extend_from_slice(&[0, i + 1, i + 2]);
        }
        raw(&v, &idx, None);
    };
    let w = (measure_text(txt, None, 54, 1.0).width / 110.0).max(1.0);
    let ink = with_alpha(INK, alpha);
    star(100.0 * w, 62.0 * w, ink, ink, 0.0);
    star(93.0 * w, 58.0 * w, Color::new(0.85, 0.1, 0.06, alpha), Color::new(0.62, 0.03, 0.04, alpha), 0.0);
    star(80.0 * w, 50.0 * w, Color::new(1.0, 0.97, 0.6, alpha), Color::new(1.0, 0.76, 0.1, alpha), 0.0);
    let size = (54.0 * pop) as u16;
    let dim = measure_text(txt, None, size, 1.0);
    text_ol(txt, c.x - dim.width / 2.0, c.y + dim.offset_y / 2.0, size as f32, Color::new(1.0, 1.0, 1.0, alpha), ink, 3.0);
}

/// Titre du jeu, dore et borde.
pub fn title(txt: &str, cx: f32, y: f32, size: u16) {
    let dark = Color::new(0.4, 0.02, 0.03, 1.0);
    text_center(txt, cx, y + 3.0, size, dark, INK, 4.0);
    text_center(txt, cx, y, size, Color::new(1.0, 0.86, 0.15, 1.0), dark, 2.0);
}
