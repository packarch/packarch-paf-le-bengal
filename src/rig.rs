//! Les deux pantins articules : Baby Kart et le Gremlin du Bengal. Chaque
//! personnage est un assemblage de sprites (tete, torse, membres) que le code
//! place et fait tourner autour de leurs articulations.

use crate::atlas::*;
use crate::gfx::*;
use macroquad::prelude::*;
use std::f32::consts::PI;

/// Coude (ou genou) d'un membre a deux segments (cinematique inverse).
pub fn elbow(shoulder: Vec2, hand: Vec2, l1: f32, l2: f32, bend: f32) -> Vec2 {
    let d = (hand - shoulder).length().clamp(0.01, l1 + l2 - 0.001);
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let base = (hand - shoulder).normalize_or_zero();
    shoulder + base.rotate(Vec2::from_angle(cos_a.acos() * bend)) * l1
}

fn angle(d: Vec2) -> f32 {
    d.y.atan2(d.x)
}

/// Echelle d'un membre : on le retourne quand il pointe vers la gauche, pour
/// que son cote eclaire reste en haut.
fn lit(ang: f32) -> Vec2 {
    if ang.cos() < 0.0 { vec2(1.0, -1.0) } else { ONE }
}

// ---------------------------------------------------------------------------
// Baby Kart
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum TigerFace {
    Neutral,
    Effort,
    Grin,
    Sad,
}

/// Pose du corps de Baby Kart (les bras sont diriges par le jeu).
#[derive(Clone, Copy)]
pub struct TigerPose {
    /// Avancee des epaules (m) : le torse se penche d'autant.
    pub lean: f32,
    /// Abaissement du bassin (m) : les genoux plient.
    pub crouch: f32,
    /// Inclinaison supplementaire du torse (rad, positif = vers l'avant).
    pub twist: f32,
    /// Angle de la tete (rad, positif = vers le haut).
    pub look: f32,
    /// Pas du pied avant : avancee (m) et hauteur (m).
    pub step: Vec2,
    pub face: TigerFace,
}

impl Default for TigerPose {
    fn default() -> Self {
        Self { lean: 0.0, crouch: 0.0, twist: 0.0, look: 0.0, step: Vec2::ZERO, face: TigerFace::Neutral }
    }
}

const ARM_L: f32 = 0.34;
const THIGH_L: f32 = 0.50;
const SHIN_L: f32 = 0.48;
const BACK_TINT: Color = Color::new(0.72, 0.72, 0.8, 1.0);

pub struct Tiger<'a> {
    art: &'a Art,
    v: &'a View,
    time: f32,
    pose: TigerPose,
    hips: Vec2,
    torso: f32, // angle du torse dans le monde
    pub shoulder_back: Vec2,
    pub shoulder_front: Vec2,
    neck: Vec2,
}

impl<'a> Tiger<'a> {
    pub fn new(art: &'a Art, v: &'a View, time: f32, pose: TigerPose) -> Self {
        let breathe = (time * 2.2).sin();
        let hips = vec2(-0.60 + pose.lean * 0.35, 1.03 - pose.crouch + breathe * 0.005);
        let torso = -((pose.lean * 0.65 / 0.79).clamp(-0.9, 0.9).asin() + pose.twist);
        let rot = Vec2::from_angle(torso);
        let up = breathe * 0.008;
        Self {
            art,
            v,
            time,
            pose,
            hips,
            torso,
            shoulder_back: hips + rot.rotate(vec2(-0.06, 0.81 + up)),
            shoulder_front: hips + rot.rotate(vec2(0.13, 0.77 + up)),
            neck: hips + rot.rotate(vec2(0.12, 0.94 + up * 1.5)),
        }
    }

    /// Centre de la tete (pour y accrocher une bulle).
    pub fn head(&self) -> Vec2 {
        self.neck + vec2(0.02, 0.26)
    }

    fn leg(&self, hip: Vec2, ankle: Vec2, tint: Color) {
        let knee = elbow(hip, ankle, THIGH_L, SHIN_L, 1.0);
        let (a1, a2) = (angle(knee - hip), angle(ankle - knee));
        self.art.draw(self.v, TIGER_THIGH, hip, a1, ONE, tint);
        self.art.draw(self.v, TIGER_SHIN, knee, a2, ONE, tint);
        self.art.draw(self.v, TIGER_FOOT, ankle, 0.0, ONE, tint);
    }

    /// Queue et jambes (tout ce qui passe derriere le corps).
    pub fn draw_legs(&self) {
        let v = self.v;
        let base = self.hips + vec2(-0.3, 0.04);
        let n = 16;
        let pts: Vec<Vec2> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                base + vec2(
                    -0.57 * t,
                    -0.45 * (PI * t).sin() + 0.72 * t * t + (self.time * 3.0 + t * 3.0).sin() * 0.05 * t,
                )
            })
            .collect();
        ribbon(v, &pts, 0.115, 0.085, 0.022, |i| {
            if i % 4 == 2 || i >= n - 2 {
                Color::new(0.17, 0.17, 0.19, 1.0)
            } else if i % 4 == 0 {
                Color::new(0.55, 0.55, 0.59, 1.0)
            } else {
                Color::new(0.61, 0.61, 0.65, 1.0)
            }
        });

        let st = self.pose.step;
        self.leg(self.hips + vec2(-0.15, -0.02), vec2(-0.89, 0.10), BACK_TINT);
        self.leg(self.hips + vec2(0.13, -0.02), vec2(-0.32 + st.x, 0.10 + st.y), WHITE);
    }

    /// Torse, short et tete.
    pub fn draw_body(&self) {
        let (art, v) = (self.art, self.v);
        art.draw(v, TIGER_TORSO, self.hips, self.torso, ONE, WHITE);
        art.draw(v, TIGER_SHORTS, self.hips, self.torso * 0.5, ONE, WHITE);
        let blink = (self.time % 4.0) < 0.13;
        let head = match self.pose.face {
            TigerFace::Neutral if blink => TIGER_HEAD_BLINK,
            TigerFace::Neutral => TIGER_HEAD,
            TigerFace::Effort => TIGER_HEAD_EFFORT,
            TigerFace::Grin => TIGER_HEAD_GRIN,
            TigerFace::Sad => TIGER_HEAD_SAD,
        };
        art.draw(v, head, self.neck, self.torso * 0.35 + self.pose.look, ONE, WHITE);
    }

    /// Un bras, de l'epaule jusqu'a `hand` (`bend` : sens du coude, -1 ou 1).
    pub fn arm(&self, back: bool, hand: Vec2, bend: f32) {
        let (s, tint) = if back { (self.shoulder_back, BACK_TINT) } else { (self.shoulder_front, WHITE) };
        let e = elbow(s, hand, ARM_L, ARM_L, bend);
        let (a1, a2) = (angle(e - s), angle(hand - e));
        self.art.draw(self.v, TIGER_ARM, s, a1, lit(a1), tint);
        self.art.draw(self.v, TIGER_FOREARM, e, a2, lit(a2), tint);
    }

    /// Un poing.
    pub fn hand(&self, back: bool, pos: Vec2, ang: f32) {
        self.art.draw(self.v, TIGER_HAND, pos, ang, lit(ang), if back { BACK_TINT } else { WHITE });
    }
}

// ---------------------------------------------------------------------------
// Le Gremlin du Bengal
// ---------------------------------------------------------------------------

const BENGAL: Color = Color::new(0.88, 0.63, 0.29, 1.0);
const BENGAL_RING: Color = Color::new(0.29, 0.16, 0.07, 1.0);

#[derive(Clone, Copy, PartialEq)]
pub enum BengalFace {
    Calm,
    Smug,
    Blink,
    Scared,
    Ko,
}

#[derive(Clone, Copy)]
pub enum BengalTail {
    /// Libre : `swish` la fait onduler, `lift` la dresse.
    Free { swish: f32, lift: f32 },
    /// Tenue par une main, a cette position du monde.
    Held(Vec2),
    /// Arrachee.
    Torn,
}

/// Tout ce qu'il faut pour dessiner le bengal. Il est dessine en miroir (il
/// regarde vers la gauche quand `ang` vaut 0).
pub struct Bengal {
    pub pos: Vec2,
    pub ang: f32,
    pub face: BengalFace,
    /// Angles des pattes dans le repere du corps (-PI/2 = vers le bas) :
    /// arriere et avant du fond, puis arriere et avant du premier plan.
    pub legs: [f32; 4],
    pub tail: BengalTail,
    /// Ecrasement (positif = aplati, negatif = etire).
    pub squash: f32,
    pub head_tilt: f32,
    pub damage: f32,
    pub gore: bool,
    pub helmet: bool,
}

/// Angle a donner a une patte (dans le repere du corps) pour qu'elle pointe
/// dans la direction `world` du monde.
pub fn leg_toward(body_ang: f32, world: f32) -> f32 {
    PI + body_ang - world
}

/// Anneaux de la queue du bengal.
pub fn bengal_tail_color(i: usize, n: usize) -> Color {
    if i + 2 >= n || i % 3 == 2 { BENGAL_RING } else { BENGAL }
}

impl Bengal {
    pub fn draw(&self, art: &Art, v: &View) {
        let q = vec2(1.0 + 0.3 * self.squash, 1.0 - 0.3 * self.squash);
        let rot = Vec2::from_angle(self.ang);
        let t = |l: Vec2| self.pos + rot.rotate(vec2(-l.x * q.x, l.y * q.y));
        let far = Color::new(0.76, 0.72, 0.78, 1.0);

        // queue
        let root = vec2(-0.25, 0.03);
        match self.tail {
            BengalTail::Free { swish, lift } => {
                let n = 12;
                let pts: Vec<Vec2> = (0..=n)
                    .map(|i| {
                        let k = i as f32 / n as f32;
                        t(root + vec2(-0.31 * k, (0.22 + lift) * k * k + swish * k * k * 0.5))
                    })
                    .collect();
                ribbon(v, &pts, 0.058, 0.04, 0.014, |i| bengal_tail_color(i, n));
            }
            BengalTail::Held(hand) => {
                let a = t(root);
                let n = 8;
                let pts: Vec<Vec2> = (0..=n).map(|i| a.lerp(hand, i as f32 / n as f32)).collect();
                ribbon(v, &pts, 0.055, 0.04, 0.014, |i| bengal_tail_color(i, n));
            }
            BengalTail::Torn => {
                if self.gore {
                    art.draw(v, GORE_CUT, t(root), self.ang, vec2(0.3, 0.28), WHITE);
                }
            }
        }

        let leg = |hip: Vec2, a: f32, tint: Color| art.draw(v, BENGAL_LEG, t(hip), self.ang - a, FLIP, tint);
        leg(vec2(-0.15, -0.06), self.legs[0], far);
        leg(vec2(0.17, -0.06), self.legs[1], far);

        art.draw(v, BENGAL_BODY, self.pos, self.ang, vec2(-q.x, q.y), WHITE);
        if self.gore {
            let wounds = [(0.05, 0.03, 1.2, 0.3), (-0.14, 0.0, 1.0, -0.4), (0.15, -0.02, 0.8, 0.9), (-0.04, -0.06, 1.0, 0.1), (0.2, 0.06, 0.8, -0.2)];
            let n = (self.damage * wounds.len() as f32).ceil() as usize;
            for &(x, y, s, a) in wounds.iter().take(n) {
                art.draw(v, WOUND, t(vec2(x, y)), self.ang + a, vec2(-s, s), WHITE);
            }
        }

        leg(vec2(-0.2, -0.07), self.legs[2], WHITE);
        leg(vec2(0.11, -0.07), self.legs[3], WHITE);

        let head = match self.face {
            BengalFace::Calm => BENGAL_HEAD,
            BengalFace::Smug => BENGAL_HEAD_SMUG,
            BengalFace::Blink => BENGAL_HEAD_BLINK,
            BengalFace::Scared => BENGAL_HEAD_SCARED,
            BengalFace::Ko => BENGAL_HEAD_KO,
        };
        let hp = t(vec2(0.27, 0.10));
        art.draw(v, head, hp, self.ang - self.head_tilt, FLIP, WHITE);
        if self.gore && self.damage > 0.5 {
            art.draw(v, WOUND, hp + rot.rotate(vec2(0.04, 0.03)), self.ang + 0.6, vec2(0.7, 0.7), WHITE);
        }
        if self.helmet {
            art.draw(v, HELMET, hp, 0.0, ONE, WHITE);
        }
    }
}
