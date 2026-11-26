//! Paf le Bengal : Baseball — Baby Kart, un grand chat tigre gris, envoie le Gremlin du Bengal
//! le plus loin possible d'un coup de batte.
//!
//! Commandes :
//!   Clic / Espace : faire sauter le bengal, puis FRAPPER au bon moment
//!   G             : activer / desactiver le gore
//!   I / bouton i  : infos (version et nouveautes), met le jeu en pause
//!   Echap         : quitter

use macroquad::prelude::*;
use packarch_paf_le_bengal::atlas::*;
use packarch_paf_le_bengal::gfx::*;
use packarch_paf_le_bengal::rig::*;
use packarch_paf_le_bengal::Infos;
use macroquad::rand::gen_range;
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Constantes de jeu (unites : metres, secondes)
// ---------------------------------------------------------------------------

const G: f32 = 9.81;
const DT: f32 = 1.0 / 120.0;
const DRAG: f32 = 0.0022; // trainee quadratique
const MU: f32 = 0.55; // frottement au sol

// Swing : les bras tournent autour de l'epaule, la batte est tenue dans les
// mains avec un retard de poignet qui se "relache" au moment de l'impact.
const SHOULDER: Vec2 = Vec2::new(-0.52, 1.82);
const ARM_R: f32 = 0.5; // distance epaule -> mains
const BAT_LEN: f32 = 1.25; // depuis les mains
const BAT_SWEET: f32 = 0.7; // position ideale de l'impact le long de la batte
const BAT_MID_DEG: f32 = -32.5; // angle de batte au moment le plus rapide

const PHI_READY: f32 = 125.0; // angle des bras en garde (degres)
const PHI_WIND: f32 = 150.0; // armement
const PHI_CONTACT: f32 = 327.5; // vitesse max
const PHI_END: f32 = 430.0; // accompagnement
const LAG_READY: f32 = 55.0; // poignets casses en garde
const LAG_WIND: f32 = 70.0;
const LAG_END: f32 = -30.0;

const WINDUP_TIME: f32 = 0.08;
const SWING_TIME: f32 = 0.30;
const HOLD_TIME: f32 = 0.35;
const RETURN_TIME: f32 = 0.6;

const DROP_X: f32 = 0.62;
const BRANCH_Y: f32 = 3.95;
const CAT_R: f32 = 0.2;

/// Fichier du record, dans ~/.local/share/packarch-paf-le-bengal/
const SAVE_FILE: &str = "meilleur_score.txt";

/// Pelage du bengal (pour les lambeaux).
const FUR: Color = Color::new(0.88, 0.63, 0.29, 1.0);

// ---------------------------------------------------------------------------
// Entites gore
// ---------------------------------------------------------------------------

struct Particle {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    shade: f32,
    life: f32,
}

struct Decal {
    x: f32,
    w: f32,
    shade: f32,
}

struct Piece {
    pos: Vec2,
    vel: Vec2,
    ang: f32,
    spin: f32,
    size: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum PartKind {
    Head,
    TorsoFront,
    TorsoBack,
    Leg,
    Tail,
}

struct BodyPart {
    kind: PartKind,
    pos: Vec2,
    vel: Vec2,
    ang: f32,
    spin: f32,
    r: f32, // rayon de contact avec le sol
    bleed: f32,
}

struct Mine {
    x: f32,
    used: bool,
}

struct Explosion {
    pos: Vec2,
    age: f32,
}

const EXPLOSION_TIME: f32 = 0.9;
/// Rayon de detection d'une mine (m).
const MINE_RADIUS: f32 = 3.3;

/// Distance d'avance (m) sur laquelle les mines sont generees devant le chat.
const MINE_LOOKAHEAD: f32 = 150.0;

/// Premiere mine de la partie.
fn first_mine_x() -> f32 {
    DROP_X + gen_range(10.0, 18.0)
}

/// Ecart jusqu'a la mine suivante : il grandit avec la distance,
/// les mines se font donc de plus en plus rares.
fn mine_gap(x: f32) -> f32 {
    let d = (x - DROP_X).max(0.0);
    gen_range(7.0, 13.0) * (1.0 + d / 600.0)
}

// ---------------------------------------------------------------------------
// Etat du jeu
// ---------------------------------------------------------------------------

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Perched,
    Falling,
    Flying,
    Sliding,
    Done,
    Missed,
}

struct Launch {
    quality: f32,
    angle_deg: f32,
    speed: f32,
}

struct Game {
    phase: Phase,
    phase_t: f32,
    pos: Vec2,
    vel: Vec2,
    ang: f32,
    spin: f32,
    swing_t: Option<f32>,
    bat_blood: f32,
    damage: f32,
    max_height: f32,
    trail_acc: f32,
    launch: Option<Launch>,

    particles: Vec<Particle>,
    decals: Vec<Decal>,
    pieces: Vec<Piece>,
    splats: Vec<Splat>,
    mines: Vec<Mine>,
    next_mine_x: f32, // position de la prochaine mine a generer
    explosions: Vec<Explosion>,
    mines_hit: u32,
    forced_mines: u32, // mines garanties restantes dans la chaine
    auto_perfect: bool, // mode test PAF_PARFAIT=1 : lacher et frappe automatiques
    parts: Vec<BodyPart>,
    dismembered: bool,

    view: View,
    trauma: f32,     // intensite de secousse (0..1), decroit
    kick: Vec2,      // recul directionnel de la camera (px)
    kick_vel: Vec2,
    punch: f32,      // petit zoom a l'impact
    paf: Option<(Vec2, f32)>, // bulle "PAF !" (position monde, age)
    hitstop: f32,
    squash_t: f32, // temps depuis le dernier choc (rebond elastique du bengal)
    time: f32,
    art: Art,

    best: f32,
    history: Vec<f32>,
    msg: String,
    msg_t: f32,
    new_record: bool,
    gore: bool,
}

fn perch_pos() -> Vec2 {
    vec2(DROP_X, BRANCH_Y + 0.07 + 0.14)
}

/// Pose du swing : angle des bras (phi) et retard des poignets (lag), en degres.
/// La vitesse des bras suit un profil triangulaire qui culmine a PHI_CONTACT.
fn swing_angles(u: f32) -> (f32, f32) {
    let u = u.clamp(0.0, 1.0);
    let a1 = PHI_CONTACT - PHI_WIND;
    let a2 = PHI_END - PHI_CONTACT;
    let peak = a1 / (a1 + a2);
    let wmax = 2.0 * (a1 + a2);
    let phi = if u < peak {
        PHI_WIND + wmax * u * u / (2.0 * peak)
    } else {
        let d = u - peak;
        PHI_CONTACT + wmax * d - wmax * d * d / (2.0 * (1.0 - peak))
    };
    let lag = if u < peak {
        LAG_WIND * (1.0 - smooth(u / peak))
    } else {
        LAG_END * smooth((u - peak) / (1.0 - peak))
    };
    (phi, lag)
}

#[derive(Clone, Copy)]
struct Pose {
    hands: Vec2,
    bat: f32,   // angle de la batte (radians, non normalise)
    speed: f32, // vitesse angulaire de la batte, normalisee 0..1
    lean: f32,  // inclinaison du corps vers l'avant pendant le swing (m)
}

fn bat_swing_angle(u: f32) -> f32 {
    let (phi, lag) = swing_angles(u);
    phi - lag
}

fn bat_speed_norm(u: f32) -> f32 {
    let h = 0.002;
    let w = |u: f32| (bat_swing_angle(u + h) - bat_swing_angle(u - h)) / (2.0 * h);
    let mut max = 1.0f32;
    for i in 0..=100 {
        max = max.max(w(i as f32 / 100.0));
    }
    (w(u) / max).clamp(0.0, 1.0)
}

fn pose(swing_t: Option<f32>, time: f32) -> Pose {
    let (phi, lag, speed, swing) = match swing_t {
        None => {
            let breathe = (time * 2.0).sin() * 2.0;
            (PHI_READY + breathe, LAG_READY + breathe, 0.0, 0.0)
        }
        Some(t) if t < WINDUP_TIME => {
            let k = (t / WINDUP_TIME * PI / 2.0).sin();
            (
                PHI_READY + (PHI_WIND - PHI_READY) * k,
                LAG_READY + (LAG_WIND - LAG_READY) * k,
                0.0,
                0.0,
            )
        }
        Some(t) if t < WINDUP_TIME + SWING_TIME => {
            let u = (t - WINDUP_TIME) / SWING_TIME;
            let (phi, lag) = swing_angles(u);
            (phi, lag, bat_speed_norm(u), u)
        }
        Some(t) if t < WINDUP_TIME + SWING_TIME + HOLD_TIME => (PHI_END, LAG_END, 0.0, 1.0),
        Some(t) => {
            let k = smooth((t - WINDUP_TIME - SWING_TIME - HOLD_TIME) / RETURN_TIME);
            (
                PHI_END + (PHI_READY + 360.0 - PHI_END) * k,
                LAG_END + (LAG_READY - LAG_END) * k,
                0.0,
                1.0 - k,
            )
        }
    };
    let lean = (swing * PI).sin() * 0.1;
    Pose {
        hands: SHOULDER + vec2(lean, 0.0) + Vec2::from_angle(phi.to_radians()) * ARM_R,
        bat: (phi - lag).to_radians(),
        speed,
        lean,
    }
}

impl Game {
    fn new() -> Self {
        let best = packarch_paf_le_bengal::load_record(SAVE_FILE);
        Game {
            phase: Phase::Perched,
            phase_t: 0.0,
            pos: perch_pos(),
            vel: Vec2::ZERO,
            ang: 0.0,
            spin: 0.0,
            swing_t: None,
            bat_blood: 0.0,
            damage: 0.0,
            max_height: 0.0,
            trail_acc: 0.0,
            launch: None,
            particles: Vec::new(),
            decals: Vec::new(),
            pieces: Vec::new(),
            splats: Vec::new(),
            mines: Vec::new(),
            next_mine_x: first_mine_x(),
            explosions: Vec::new(),
            mines_hit: 0,
            forced_mines: 0,
            auto_perfect: std::env::var("PAF_PARFAIT").is_ok_and(|v| v == "1"),
            parts: Vec::new(),
            dismembered: false,
            view: View {
                cam: vec2(0.5, 0.0),
                s: 100.0,
                ground_sy: 600.0,
                anchor_x: 400.0,
                shake: Vec2::ZERO,
                zoom: 1.0,
            },
            trauma: 0.0,
            kick: Vec2::ZERO,
            kick_vel: Vec2::ZERO,
            punch: 0.0,
            paf: None,
            hitstop: 0.0,
            squash_t: 10.0,
            time: 0.0,
            art: Art::load(),
            best,
            history: Vec::new(),
            msg: String::new(),
            msg_t: 0.0,
            new_record: false,
            gore: true,
        }
    }

    fn reset(&mut self) {
        self.set_phase(Phase::Perched);
        self.pos = perch_pos();
        self.vel = Vec2::ZERO;
        self.ang = 0.0;
        self.spin = 0.0;
        self.swing_t = None;
        self.damage = 0.0;
        self.max_height = 0.0;
        self.launch = None;
        self.new_record = false;
        self.particles.clear();
        self.splats.clear();
        self.explosions.clear();
        self.mines.clear();
        self.next_mine_x = first_mine_x();
        self.mines_hit = 0;
        self.forced_mines = 0;
        self.dismembered = false;
        self.paf = None;
        // les restes des lancers precedents restent par terre (sans saigner)
        for p in self.parts.iter_mut() {
            p.bleed = 0.0;
        }
        if self.parts.len() > 40 {
            let n = self.parts.len() - 40;
            self.parts.drain(0..n);
        }
        // Les taches et morceaux restent sur le terrain d'un lancer a l'autre.
        if self.decals.len() > 500 {
            let n = self.decals.len() - 500;
            self.decals.drain(0..n);
        }
        if self.pieces.len() > 40 {
            let n = self.pieces.len() - 40;
            self.pieces.drain(0..n);
        }
    }

    fn set_phase(&mut self, p: Phase) {
        self.phase = p;
        self.phase_t = 0.0;
    }

    fn say(&mut self, s: &str) {
        self.msg = s.to_string();
        self.msg_t = 2.2;
    }

    // ---------------------------------------------------------------- input
    fn input(&mut self) {
        if is_key_pressed(KeyCode::G) {
            self.gore = !self.gore;
        }
        let action = is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space);
        if !action {
            return;
        }
        match self.phase {
            Phase::Perched => {
                self.set_phase(Phase::Falling);
                self.vel = vec2(0.0, 1.3);
            }
            Phase::Falling => {
                if self.swing_t.is_none() {
                    self.swing_t = Some(0.0);
                }
            }
            Phase::Done | Phase::Missed
                if self.phase_t > if self.gore { 1.8 } else { 0.6 } =>
            {
                self.reset()
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- physique
    fn step(&mut self, dt: f32) {
        self.time += dt;
        self.msg_t -= dt;
        self.update_splats(dt);
        for e in self.explosions.iter_mut() {
            e.age += dt;
        }
        self.explosions.retain(|e| e.age < EXPLOSION_TIME);
        self.spawn_mines();
        if let Some((_, age)) = &mut self.paf {
            *age += dt;
            if *age > 0.5 {
                self.paf = None;
            }
        }

        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            return;
        }
        self.phase_t += dt;
        self.squash_t += dt;
        if self.auto_perfect {
            self.auto_play();
        }
        self.bat_blood = (self.bat_blood - dt * 0.02).max(0.0);

        // Coup de batte (avec sous-pas pour ne pas "traverser" le chat)
        if let Some(t) = self.swing_t {
            let nt = t + dt;
            self.swing_t = Some(nt);
            // le pied avant se plante : petit nuage de poussiere
            let plant = WINDUP_TIME + 0.4 * SWING_TIME;
            if t < plant && nt >= plant {
                for _ in 0..10 {
                    self.particles.push(Particle {
                        pos: vec2(-0.12 + gen_range(-0.1, 0.1), 0.05),
                        vel: vec2(gen_range(-1.6, 2.2), gen_range(0.3, 1.6)),
                        size: gen_range(0.06, 0.13),
                        shade: -1.0,
                        life: gen_range(0.3, 0.7),
                    });
                }
            }
            let active = WINDUP_TIME..WINDUP_TIME + SWING_TIME;
            if self.phase == Phase::Falling && t < active.end && nt > active.start {
                const SUB: usize = 8;
                for k in 1..=SUB {
                    let tt = t + dt * k as f32 / SUB as f32;
                    if !active.contains(&tt) {
                        continue;
                    }
                    let p = pose(Some(tt), self.time);
                    if let Some(r) = self.bat_contact(&p) {
                        self.do_hit(&p, r);
                        break;
                    }
                }
            }
        }

        match self.phase {
            Phase::Perched => {}
            Phase::Falling => {
                self.vel.y -= G * dt;
                self.pos += self.vel * dt;
                self.ang = (self.time * 9.0).sin() * 0.25;
                if self.pos.y <= CAT_R {
                    self.pos.y = CAT_R;
                    let impact = -self.vel.y;
                    self.vel = Vec2::ZERO;
                    self.ground_gore(impact.max(9.0));
                    self.ang = PI;
                    self.history_push(0.0);
                    self.say("MANQUE !");
                    self.set_phase(Phase::Missed);
                }
            }
            Phase::Flying => {
                self.vel.y -= G * dt;
                let sp = self.vel.length();
                self.vel -= self.vel * sp * DRAG * dt;
                self.pos += self.vel * dt;
                self.ang += self.spin * dt;
                self.max_height = self.max_height.max(self.pos.y - CAT_R);

                // traine de gouttes quand le chat est bien amoche
                if self.gore && self.damage > 0.25 && gen_range(0.0, 1.0) < self.damage * 0.6 {
                    self.particles.push(Particle {
                        pos: self.pos,
                        vel: self.vel * 0.3 + vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)),
                        size: gen_range(0.02, 0.05),
                        shade: gen_range(0.0, 1.0),
                        life: 6.0,
                    });
                }

                if self.pos.y <= CAT_R {
                    self.pos.y = CAT_R;
                    let impact = -self.vel.y;
                    if self.check_mine() {
                        // BOUM : relance geree par explode()
                    } else if impact > 3.5 {
                        self.vel.y = impact * 0.42;
                        self.vel.x *= 0.72;
                        self.spin = -self.vel.x * gen_range(1.5, 3.0);
                        self.ground_gore(impact);
                    } else {
                        self.vel.y = 0.0;
                        self.set_phase(Phase::Sliding);
                    }
                }
            }
            Phase::Sliding => {
                let old_x = self.pos.x;
                self.vel.x = (self.vel.x - MU * G * dt).max(0.0);
                self.pos.x += self.vel.x * dt;
                let target = (self.ang / PI).round() * PI;
                self.ang += (target - self.ang) * (1.0 - (-10.0 * dt).exp());
                self.trail_acc += self.pos.x - old_x;
                if self.gore && self.trail_acc > 0.18 {
                    self.trail_acc = 0.0;
                    self.decals.push(Decal {
                        x: self.pos.x - 0.1,
                        w: gen_range(0.08, 0.16) * (0.5 + self.damage),
                        shade: gen_range(0.0, 1.0),
                    });
                }
                if self.check_mine() {
                    // relance par une mine
                } else if self.vel.x <= 0.01 {
                    self.finish();
                }
            }
            Phase::Done | Phase::Missed => {
                // on laisse la camera zoomer, puis ca eclate
                if self.gore && !self.dismembered && self.phase_t > 0.9 {
                    self.dismember();
                }
            }
        }

        self.update_particles(dt);
        self.update_pieces(dt);
        self.update_parts(dt);
    }

    /// Le bengal eclate en morceaux.
    fn dismember(&mut self) {
        self.dismembered = true;
        let flip = -1.0;
        let rot = Vec2::from_angle(self.ang);
        let center = self.pos;
        let world = |l: Vec2| center + rot.rotate(vec2(l.x * flip, l.y));

        let spawn = |kind: PartKind, local: Vec2, r: f32, parts: &mut Vec<BodyPart>| {
            let pos = world(local);
            let out = (pos - center).normalize_or_zero();
            parts.push(BodyPart {
                kind,
                pos,
                vel: out * gen_range(2.5, 6.0) + vec2(gen_range(-1.5, 1.5), gen_range(3.5, 7.5)),
                ang: self.ang + if flip < 0.0 { PI } else { 0.0 },
                spin: gen_range(-14.0, 14.0),
                r,
                bleed: gen_range(2.5, 4.5),
            });
        };
        let mut new_parts = Vec::new();
        spawn(PartKind::Head, vec2(0.27, 0.1), 0.1, &mut new_parts);
        spawn(PartKind::TorsoFront, vec2(0.12, 0.0), 0.12, &mut new_parts);
        spawn(PartKind::TorsoBack, vec2(-0.12, 0.0), 0.12, &mut new_parts);
        for x in [-0.16, -0.08, 0.12, 0.2] {
            spawn(PartKind::Leg, vec2(x, -0.13), 0.035, &mut new_parts);
        }
        spawn(PartKind::Tail, vec2(-0.38, 0.1), 0.03, &mut new_parts);
        self.parts.extend(new_parts);

        // geyser de sang
        for _ in 0..180 {
            let a = gen_range(0.15, PI - 0.15);
            self.particles.push(Particle {
                pos: self.pos + vec2(gen_range(-0.15, 0.15), gen_range(-0.1, 0.1)),
                vel: Vec2::from_angle(a) * gen_range(1.5, 9.0),
                size: gen_range(0.015, 0.06),
                shade: gen_range(0.0, 1.0),
                life: 6.0,
            });
        }
        self.decals.push(Decal { x: self.pos.x, w: 0.6, shade: 0.2 });
        for _ in 0..gen_range(5, 10) {
            self.add_splat();
        }
        self.add_trauma(0.7);
        self.punch = 0.08;
        self.hitstop = 0.1;
        if !self.new_record {
            self.say("EN MORCEAUX !");
        }
    }

    fn update_parts(&mut self, dt: f32) {
        let mut drops = Vec::new();
        for p in self.parts.iter_mut() {
            p.bleed = (p.bleed - dt).max(0.0);
            let moving = p.vel != Vec2::ZERO;
            if p.bleed > 0.0 && gen_range(0.0, 1.0) < 0.35 {
                drops.push(Particle {
                    pos: p.pos,
                    vel: p.vel * 0.2 + vec2(gen_range(-0.6, 0.6), gen_range(0.0, 1.2)),
                    size: gen_range(0.012, 0.035),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
            if !moving {
                continue;
            }
            p.vel.y -= G * dt;
            p.pos += p.vel * dt;
            p.ang += p.spin * dt;
            if p.pos.y <= p.r {
                p.pos.y = p.r;
                if p.vel.y < -1.5 {
                    p.vel.y = -p.vel.y * 0.3;
                    p.vel.x *= 0.6;
                    p.spin *= 0.6;
                    if p.bleed > 0.0 {
                        drops.push(Particle {
                            pos: vec2(p.pos.x, 0.01),
                            vel: Vec2::ZERO,
                            size: 0.06,
                            shade: 0.3,
                            life: 6.0,
                        });
                    }
                } else {
                    p.vel.y = 0.0;
                    p.vel.x *= 1.0 - 5.0 * dt;
                    p.spin *= 1.0 - 8.0 * dt;
                    if p.vel.x.abs() < 0.05 {
                        p.vel = Vec2::ZERO;
                    }
                }
            }
        }
        if self.gore {
            self.particles.extend(drops);
        }
    }

    /// Genere les mines devant le chat, sans limite de distance.
    fn spawn_mines(&mut self) {
        while self.next_mine_x < self.pos.x + MINE_LOOKAHEAD {
            let x = self.next_mine_x;
            self.next_mine_x += mine_gap(x);
            // ne pas coller une mine posee au point de chute
            if self.mines.iter().any(|m| (m.x - x).abs() <= 2.0 * MINE_RADIUS) {
                continue;
            }
            let i = self.mines.iter().position(|m| m.x > x).unwrap_or(self.mines.len());
            self.mines.insert(i, Mine { x, used: false });
        }
        // oublier les mines loin derriere
        let behind = self.pos.x - MINE_LOOKAHEAD;
        self.mines.retain(|m| m.x > behind);
    }

    /// Declenche une mine si le chat est dessus.
    fn check_mine(&mut self) -> bool {
        let x = self.pos.x;
        match self.mines.iter().position(|m| !m.used && (m.x - x).abs() < MINE_RADIUS) {
            Some(i) => {
                self.explode(i);
                true
            }
            None => false,
        }
    }

    fn explode(&mut self, i: usize) {
        self.mines[i].used = true;
        let x = self.mines[i].x;
        self.mines_hit += 1;
        self.squash_t = 0.0;
        self.explosions.push(Explosion { pos: vec2(x, 0.3), age: 0.0 });
        self.decals.push(Decal { x, w: 0.9, shade: -1.0 }); // cratere

        self.pos.y = CAT_R + 0.05;
        self.vel.y = gen_range(16.0, 24.0);
        self.vel.x = self.vel.x.max(4.0) + gen_range(6.0, 12.0);
        self.spin = -gen_range(15.0, 30.0);
        self.add_trauma(1.0);
        self.kick_vel += vec2(0.0, -900.0);
        self.punch = 0.12;
        self.hitstop = 0.08;
        self.damage = 1.0;
        self.set_phase(Phase::Flying);
        self.say(if self.mines_hit > 1 { "ENCORE BOUM !" } else { "BOUM !" });
        self.forced_mines = self.forced_mines.saturating_sub(1);
        self.plant_mine_on_landing();

        // feu
        for _ in 0..45 {
            self.particles.push(Particle {
                pos: vec2(x + gen_range(-0.3, 0.3), 0.2),
                vel: vec2(gen_range(-6.0, 6.0), gen_range(2.0, 12.0)),
                size: gen_range(0.12, 0.3),
                shade: -2.0,
                life: gen_range(0.3, 0.8),
            });
        }
        // fumee / terre
        for _ in 0..25 {
            self.particles.push(Particle {
                pos: vec2(x + gen_range(-0.4, 0.4), 0.2),
                vel: vec2(gen_range(-4.0, 4.0), gen_range(1.0, 7.0)),
                size: gen_range(0.15, 0.35),
                shade: -1.0,
                life: gen_range(0.8, 1.6),
            });
        }
        if self.gore {
            for _ in 0..130 {
                self.particles.push(Particle {
                    pos: self.pos + vec2(gen_range(-0.15, 0.15), gen_range(-0.1, 0.1)),
                    vel: vec2(gen_range(-8.0, 14.0), gen_range(2.0, 20.0)),
                    size: gen_range(0.02, 0.09),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
            for _ in 0..3 {
                self.pieces.push(Piece {
                    pos: self.pos,
                    vel: vec2(gen_range(-5.0, 12.0), gen_range(8.0, 20.0)),
                    ang: gen_range(0.0, TAU),
                    spin: gen_range(-20.0, 20.0),
                    size: gen_range(0.05, 0.11),
                });
            }
            for _ in 0..gen_range(4, 9) {
                self.add_splat();
            }
        }
    }

    /// Si la chaine de mines garanties n'est pas finie, simule le vol en cours
    /// (meme integration que step) et pose une mine pile au point de chute.
    fn plant_mine_on_landing(&mut self) {
        if self.forced_mines == 0 {
            return;
        }
        let (mut pos, mut vel) = (self.pos, self.vel);
        for _ in 0..120 * 60 {
            vel.y -= G * DT;
            let sp = vel.length();
            vel -= vel * sp * DRAG * DT;
            pos += vel * DT;
            if pos.y <= CAT_R {
                break;
            }
        }
        let x = pos.x;
        // pas d'autre mine a cote pour ne pas voler la place de la notre
        self.mines.retain(|m| m.used || (m.x - x).abs() > 2.0 * MINE_RADIUS);
        let i = self.mines.iter().position(|m| m.x > x).unwrap_or(self.mines.len());
        self.mines.insert(i, Mine { x, used: false });
    }

    /// Mode test : lache le chat puis declenche le swing au bon moment.
    fn auto_play(&mut self) {
        match self.phase {
            Phase::Perched if self.phase_t > 1.0 => {
                self.set_phase(Phase::Falling);
                self.vel = vec2(0.0, 1.3);
            }
            Phase::Falling if self.swing_t.is_none() => {
                // le swing lance maintenant toucherait-il le chat pres de la vitesse max ?
                let hit = (0..=12).any(|k| {
                    let tt = WINDUP_TIME + SWING_TIME * (0.35 + 0.3 * k as f32 / 12.0);
                    let cat = self.pos + self.vel * tt - vec2(0.0, 0.5 * G * tt * tt);
                    self.contact_at(&pose(Some(tt), self.time), cat).is_some()
                });
                if hit {
                    self.swing_t = Some(0.0);
                }
            }
            _ => {}
        }
    }

    /// Distance le long de la batte si elle touche le chat.
    fn bat_contact(&self, p: &Pose) -> Option<f32> {
        self.contact_at(p, self.pos)
    }

    fn contact_at(&self, p: &Pose, cat: Vec2) -> Option<f32> {
        let dir = Vec2::from_angle(p.bat);
        let rel = cat - p.hands;
        let r = rel.dot(dir).clamp(0.05, BAT_LEN);
        let closest = p.hands + dir * r;
        if closest.distance(cat) < CAT_R + 0.09 {
            Some(r)
        } else {
            None
        }
    }

    fn add_trauma(&mut self, x: f32) {
        self.trauma = (self.trauma + x).min(1.0);
    }

    fn do_hit(&mut self, p: &Pose, r: f32) {
        let speed_f = p.speed.sqrt();
        let sweet = (1.0 - ((r / BAT_LEN - BAT_SWEET).abs() / 0.5)).clamp(0.2, 1.0);
        let quality = if self.auto_perfect { 1.0 } else { (speed_f * sweet).clamp(0.0, 1.0) };
        let bat_deg = (p.bat.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        let mut angle_deg = (45.0 + (bat_deg - BAT_MID_DEG) * 0.75).clamp(5.0, 85.0);
        if quality > 0.93 {
            // un coup parfait part toujours en longueur (angle ideal avec la trainee)
            angle_deg = angle_deg.clamp(32.0, 42.0);
        }
        let mut speed = 42.0 * (0.2 + 0.8 * quality) * gen_range(0.96, 1.04);

        let label = if quality > 0.93 {
            speed *= 1.08;
            "COUP PARFAIT !"
        } else if quality > 0.75 {
            "Joli coup !"
        } else if quality > 0.45 {
            "Pas mal"
        } else {
            "Coup foireux..."
        };
        self.say(label);

        let dir = Vec2::from_angle(angle_deg.to_radians());
        self.vel = dir * speed;
        self.spin = -speed * gen_range(0.4, 0.8);
        self.hitstop = 0.08 + 0.13 * quality;
        self.add_trauma(0.4 + 0.5 * quality);
        // la camera encaisse le coup dans le sens de la frappe (y ecran inverse)
        self.kick_vel += vec2(dir.x, -dir.y) * (550.0 + 1200.0 * quality);
        self.punch = 0.08 + 0.14 * quality;
        self.paf = Some((self.pos, 0.0));
        self.squash_t = 0.0;
        self.damage = (self.damage + 0.25 + 0.4 * quality).min(1.0);
        self.launch = Some(Launch { quality, angle_deg, speed });
        self.set_phase(Phase::Flying);
        // coup parfait : trois mines d'affilee, joli coup : deux
        self.forced_mines = if quality > 0.93 {
            3
        } else if quality > 0.75 {
            2
        } else {
            0
        };
        self.plant_mine_on_landing();

        if self.gore {
            self.bat_blood = 1.0;
            // le barbele arrache des lambeaux
            let shreds = 1 + (quality * 2.5) as usize;
            for _ in 0..shreds {
                self.pieces.push(Piece {
                    pos: self.pos,
                    vel: dir.rotate(Vec2::from_angle(gen_range(-0.6, 0.6))) * speed * gen_range(0.15, 0.4),
                    ang: gen_range(0.0, TAU),
                    spin: gen_range(-20.0, 20.0),
                    size: gen_range(0.04, 0.08),
                });
            }
            let n = (45.0 + 100.0 * quality) as usize;
            for i in 0..n {
                let v = if i % 4 == 0 {
                    // eclaboussure vers l'arriere (sur le tigre)
                    vec2(gen_range(-6.0, -1.0), gen_range(-1.0, 4.0))
                } else {
                    dir.rotate(Vec2::from_angle(gen_range(-0.5, 0.5)))
                        * speed
                        * gen_range(0.1, 0.55)
                };
                self.particles.push(Particle {
                    pos: self.pos + vec2(gen_range(-0.1, 0.1), gen_range(-0.1, 0.1)),
                    vel: v,
                    size: gen_range(0.02, 0.08),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
            if quality > 0.6 {
                let ns = 2 + (quality * 7.0) as usize;
                for _ in 0..ns {
                    self.add_splat();
                }
            }
        }
    }

    fn ground_gore(&mut self, impact: f32) {
        self.squash_t = 0.0;
        self.add_trauma((impact * 0.025).min(0.5));
        self.kick_vel += vec2(0.0, impact * 25.0);
        self.damage = (self.damage + impact * 0.015).min(1.0);
        if !self.gore {
            // nuage de poussiere
            for _ in 0..(impact as usize).min(25) {
                self.particles.push(Particle {
                    pos: vec2(self.pos.x, 0.05),
                    vel: vec2(gen_range(-2.0, 2.0) + self.vel.x * 0.2, gen_range(0.5, 2.5)),
                    size: gen_range(0.05, 0.12),
                    shade: -1.0, // poussiere
                    life: gen_range(0.4, 0.9),
                });
            }
            return;
        }
        let n = ((impact * 3.0) as usize).min(90);
        for _ in 0..n {
            self.particles.push(Particle {
                pos: vec2(self.pos.x + gen_range(-0.1, 0.1), 0.08),
                vel: vec2(
                    self.vel.x * gen_range(0.1, 0.6) + gen_range(-2.5, 2.5),
                    gen_range(0.5, 1.0) * impact * 0.45,
                ),
                size: gen_range(0.02, 0.07),
                shade: gen_range(0.0, 1.0),
                life: 6.0,
            });
        }
        self.decals.push(Decal {
            x: self.pos.x,
            w: 0.2 + impact * 0.03,
            shade: gen_range(0.0, 1.0),
        });
        if impact > 13.0 {
            let n = if impact > 20.0 { 2 } else { 1 };
            for _ in 0..n {
                self.pieces.push(Piece {
                    pos: self.pos,
                    vel: vec2(self.vel.x * gen_range(0.3, 0.8), impact * gen_range(0.3, 0.6)),
                    ang: gen_range(0.0, TAU),
                    spin: gen_range(-15.0, 15.0),
                    size: gen_range(0.05, 0.1),
                });
            }
        }
    }

    fn add_splat(&mut self) {
        self.splats.push(Splat::new());
    }

    fn update_splats(&mut self, dt: f32) {
        for s in self.splats.iter_mut() {
            s.life -= dt;
            s.drip += s.drip_speed * dt;
        }
        self.splats.retain(|s| s.life > 0.0);
    }

    fn update_particles(&mut self, dt: f32) {
        let mut landed = Vec::new();
        for p in self.particles.iter_mut() {
            p.life -= dt;
            if p.shade < -1.5 {
                // feu : monte et ralentit
                p.vel.y += 4.0 * dt;
                p.vel *= 1.0 - 2.5 * dt;
                p.pos += p.vel * dt;
                continue;
            }
            if p.shade < 0.0 {
                // poussiere : flotte
                p.vel *= 1.0 - 3.0 * dt;
                p.pos += p.vel * dt;
                continue;
            }
            p.vel.y -= G * dt;
            p.pos += p.vel * dt;
            if p.pos.y <= 0.0 {
                p.life = 0.0;
                if gen_range(0.0, 1.0) < 0.6 {
                    landed.push(Decal { x: p.pos.x, w: p.size * 2.5, shade: p.shade });
                }
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        self.decals.extend(landed);
        if self.particles.len() > 1500 {
            let n = self.particles.len() - 1500;
            self.particles.drain(0..n);
        }
    }

    fn update_pieces(&mut self, dt: f32) {
        for p in self.pieces.iter_mut() {
            if p.vel == Vec2::ZERO {
                continue;
            }
            p.vel.y -= G * dt;
            p.pos += p.vel * dt;
            p.ang += p.spin * dt;
            if p.pos.y <= p.size * 0.5 {
                p.pos.y = p.size * 0.5;
                if p.vel.y.abs() > 1.5 {
                    p.vel.y = -p.vel.y * 0.35;
                    p.vel.x *= 0.6;
                    p.spin *= 0.5;
                } else {
                    p.vel.y = 0.0;
                    p.vel.x *= 1.0 - 6.0 * dt;
                    p.spin *= 1.0 - 6.0 * dt;
                    if p.vel.x.abs() < 0.05 {
                        p.vel = Vec2::ZERO;
                    }
                }
            }
        }
    }

    fn history_push(&mut self, d: f32) {
        self.history.insert(0, d);
        self.history.truncate(6);
    }

    fn finish(&mut self) {
        let dist = (self.pos.x - DROP_X).max(0.0);
        self.history_push(dist);
        if dist > self.best {
            self.best = dist;
            self.new_record = true;
            packarch_paf_le_bengal::save_record(SAVE_FILE, dist);
            self.say("NOUVEAU RECORD !");
        }
        self.set_phase(Phase::Done);
    }

    fn distance(&self) -> f32 {
        match self.phase {
            Phase::Flying | Phase::Sliding | Phase::Done => (self.pos.x - DROP_X).max(0.0),
            _ => 0.0,
        }
    }

    // ---------------------------------------------------------------- camera
    fn update_camera(&mut self, dt: f32) {
        let w = screen_width();
        let h = screen_height();
        self.view.ground_sy = h - 90.0;
        self.view.anchor_x = w * 0.38;

        let (target_cam, target_s) = match self.phase {
            Phase::Perched | Phase::Falling => (vec2(0.5, 0.0), 100.0),
            Phase::Done | Phase::Missed => {
                // gros plan sur le chat, centre a l'ecran
                let s = if self.dismembered { 160.0 } else { 230.0 };
                let cx = self.pos.x + (w * 0.5 - self.view.anchor_x) / s;
                let cy = self.pos.y - (self.view.ground_sy - h * 0.68) / s;
                (vec2(cx, cy), s)
            }
            _ => {
                let usable = self.view.ground_sy - 80.0;
                let look_y = self.pos.y + self.vel.y.max(0.0) * 0.5;
                let s_h = usable / (look_y + 2.5);
                let s_v = 100.0 - self.vel.length() * 1.6;
                let s = s_h.min(s_v).clamp(9.0, 100.0);
                let visible_h = usable / s;
                let cy = (self.pos.y + 1.5 - visible_h).max(0.0);
                let cx = (self.pos.x + self.vel.x * 0.12).max(0.5);
                (vec2(cx, cy), s)
            }
        };
        let k = 1.0 - (-7.0 * dt).exp();
        let ks = 1.0 - (-6.0 * dt).exp();
        self.view.cam += (target_cam - self.view.cam) * k;
        self.view.s += (target_s - self.view.s) * ks;

        // Recul directionnel : ressort amorti (oscille une fois ou deux puis se calme)
        let acc = -self.kick * 260.0 - self.kick_vel * 16.0;
        self.kick_vel += acc * dt;
        self.kick += self.kick_vel * dt;

        // Secousse "trauma" : bruit lisse (somme de sinus) proportionnel a trauma^2
        self.trauma = (self.trauma - dt * 1.4).max(0.0);
        let t = self.time * 1.0;
        let tr = self.trauma * self.trauma;
        let noise = vec2(
            (t * 41.0).sin() + 0.6 * (t * 87.0 + 1.3).sin(),
            (t * 47.0 + 0.7).sin() + 0.6 * (t * 79.0 + 2.1).sin(),
        ) / 1.6;
        self.view.shake = noise * tr * 26.0 + self.kick;

        // Punch de zoom
        self.punch *= (-9.0 * dt).exp();
        self.view.zoom = 1.0 + self.punch;
    }

    // ---------------------------------------------------------------- rendu
    fn draw(&self) {
        let (v, art) = (&self.view, &self.art);
        self.draw_backdrop();
        self.draw_markers();
        self.draw_decals();
        self.draw_mines();
        draw_cat_tree(art, v, self.time);
        self.draw_tiger();
        for p in &self.pieces {
            ellipse(v, p.pos, p.size + 0.014, p.size * 0.6 + 0.014, p.ang, INK);
            ellipse(v, p.pos, p.size, p.size * 0.6, p.ang, FUR);
            if self.gore {
                ellipse(v, p.pos, p.size * 0.6, p.size * 0.42, p.ang + 0.3, blood(0.4));
                ellipse(v, p.pos + vec2(-0.2, 0.2) * p.size, p.size * 0.2, p.size * 0.12, p.ang, blood(1.0));
            }
        }
        if !self.dismembered {
            self.draw_bengal();
        }
        for p in &self.parts {
            self.draw_part(p);
        }
        if v.s < 45.0 && matches!(self.phase, Phase::Flying | Phase::Sliding) {
            // repere quand la camera a beaucoup dezoome
            let sp = v.p(self.pos);
            let a = ((45.0 - v.s) / 20.0).min(0.8);
            draw_circle_lines(sp.x, sp.y, 21.0, 4.0, with_alpha(INK, a * 0.6));
            draw_circle_lines(sp.x, sp.y, 20.0, 2.0, Color::new(1.0, 1.0, 1.0, a));
        }
        for e in &self.explosions {
            self.draw_explosion(e);
        }
        for p in &self.particles {
            if p.shade < -1.5 {
                // feu
                let k = (p.life / 0.8).clamp(0.0, 1.0);
                let r = p.size * (0.5 + k);
                puff(v, p.pos, r * 1.5, Color::new(1.0, 0.4 + 0.3 * k, 0.05, (k * 1.2).min(0.8)));
                ellipse(v, p.pos, r * 0.55, r * 0.55, 0.0, Color::new(1.0, 0.75 + 0.2 * k, 0.3 * k, (k * 1.6).min(1.0)));
            } else if p.shade < 0.0 {
                // poussiere, fumee
                let a = (p.life * 1.5).min(0.6);
                puff(v, p.pos, p.size * 1.6, Color::new(0.74, 0.67, 0.52, a));
            } else {
                blood_drop(v, p.pos, p.vel, p.size, p.shade);
            }
        }
        // presentation des deux protagonistes
        let alpha = match self.phase {
            Phase::Perched => 1.0,
            Phase::Falling => 1.0 - self.phase_t * 4.0,
            _ => 0.0,
        };
        if alpha > 0.0 {
            let bob = (self.time * 3.0).sin() * 3.0;
            let tiger_head = v.p(vec2(-0.35, 2.78)) + vec2(0.0, bob);
            let bengal_head = v.p(vec2(DROP_X - 0.27, BRANCH_Y + 0.58)) + vec2(0.0, -bob);
            bubble(tiger_head, "Baby Kart", alpha, 0.3);
            bubble(bengal_head, "Gremlin du Bengal", alpha, 0.3);
        }
        if let Some((pos, age)) = self.paf {
            self.draw_impact(pos, age);
            burst(v.p(pos) + vec2(-10.0, -175.0), age, "PAF !");
        }
        vignette(0.3);
        for s in &self.splats {
            s.draw();
        }
        self.draw_hud();
    }

    /// Eclat a l'impact de la batte : flash, onde et traits qui fusent.
    fn draw_impact(&self, pos: Vec2, age: f32) {
        let v = &self.view;
        let q = self.launch.as_ref().map_or(0.5, |l| l.quality);
        let k = age / 0.22;
        if k >= 1.0 {
            return;
        }
        let a = 1.0 - k;
        let grow = 1.0 - (1.0 - k).powi(3);
        let c = v.p(pos);
        let size = 0.6 + 0.6 * q;
        glow_w(v, pos, size * (1.0 + 2.0 * grow), size * (1.0 + 2.0 * grow), Color::new(1.0, 1.0, 0.92, a), Color::new(1.0, 0.9, 0.5, 0.0));
        let r = v.l(size * (0.4 + 2.4 * grow));
        ring(c, Vec2::splat(r * 0.86), Vec2::splat(r), Color::new(1.0, 1.0, 1.0, 0.0), Color::new(1.0, 1.0, 1.0, a * 0.9));
        ring(c, Vec2::splat(r), Vec2::splat(r * 1.05), Color::new(1.0, 1.0, 1.0, a * 0.9), Color::new(1.0, 1.0, 1.0, 0.0));
        // traits qui fusent, plus longs dans le sens de la frappe
        let dir = self.launch.as_ref().map_or(Vec2::X, |l| Vec2::from_angle(l.angle_deg.to_radians()));
        for i in 0..16 {
            let ang = i as f32 / 16.0 * TAU + hash(i, 77) * 0.3;
            let d = Vec2::from_angle(ang);
            let boost = 1.0 + 1.2 * d.dot(dir).max(0.0);
            let r0 = size * (0.5 + 2.6 * grow) * boost;
            let r1 = r0 + size * (0.5 + hash(i, 78)) * a * boost;
            let n = d.perp() * 0.05 * a;
            let (c0, c1) = (Color::new(1.0, 1.0, 0.85, a), Color::new(1.0, 0.9, 0.4, 0.0));
            quad4([v.p(pos + d * r0 + n), v.p(pos + d * r0 - n), v.p(pos + d * r1), v.p(pos + d * r1)], [c0, c0, c1, c1]);
        }
        // l'ecran blanchit un instant sur un beau coup
        if age < 0.07 {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(1.0, 1.0, 1.0, 0.45 * q * (1.0 - age / 0.07)));
        }
    }

    fn draw_backdrop(&self) {
        let (v, art) = (&self.view, &self.art);
        let (w, h) = (screen_width(), screen_height());
        sky(
            Color::new(0.19, 0.44, 0.86, 1.0),
            Color::new(0.52, 0.76, 0.97, 1.0),
            Color::new(0.95, 0.96, 0.9, 1.0),
            0.55,
        );
        // plus la camera monte, plus le paysage descend (parallaxe verticale)
        let lift = v.cam.y * v.s;
        let cx = v.cam.x;
        sun(vec2(w * 0.82, h * 0.17 + lift * 0.02), 44.0, self.time);
        clouds(art, cx * 2.0 + self.time * 3.0, 40.0 + lift * 0.04, h * 0.2, 0.7, 0.7, 11, 6);
        clouds(art, cx * 5.0 + self.time * 8.0, 90.0 + lift * 0.07, h * 0.24, 1.15, 0.95, 23, 5);

        let far = Hills {
            scroll: cx * 1.5,
            y0: v.ground_sy + lift * 0.12,
            base: 190.0,
            amp: 75.0,
            stretch: 1.7,
            seed: 0.7,
            top: Color::new(0.6, 0.73, 0.87, 1.0),
            bottom: Color::new(0.77, 0.86, 0.9, 1.0),
        };
        far.draw();
        let mid = Hills {
            scroll: cx * 3.5,
            y0: v.ground_sy + lift * 0.25,
            base: 120.0,
            amp: 46.0,
            stretch: 1.0,
            seed: 2.1,
            top: Color::new(0.47, 0.69, 0.55, 1.0),
            bottom: Color::new(0.62, 0.8, 0.62, 1.0),
        };
        mid.draw();
        mid.trees(art, 85.0, 0.42, 0.6, Color::new(0.8, 0.95, 0.9, 0.6), 5);
        let near = Hills {
            scroll: cx * 9.0,
            y0: v.ground_sy + lift * 0.5,
            base: 58.0,
            amp: 26.0,
            stretch: 0.8,
            seed: 4.4,
            top: Color::new(0.4, 0.65, 0.33, 1.0),
            bottom: Color::new(0.43, 0.67, 0.3, 1.0),
        };
        near.draw();
        near.trees(art, 150.0, 0.8, 0.55, Color::new(0.9, 1.0, 0.9, 1.0), 9);
        ground(art, v);
    }

    fn draw_markers(&self) {
        let (v, art) = (&self.view, &self.art);
        let w = screen_width();
        let step = if v.s > 40.0 {
            5.0
        } else if v.s > 16.0 {
            10.0
        } else {
            25.0
        };
        // les jalons gardent une taille lisible quand la camera s'eloigne
        let big = (34.0 / (0.5 * v.s)).max(1.0);
        let left = v.cam.x - v.anchor_x / v.s - step;
        let right = v.cam.x + (w - v.anchor_x) / v.s + step;
        let mut d = ((left - DROP_X) / step).floor().max(0.0) * step;
        while DROP_X + d < right {
            let x = DROP_X + d;
            art.draw(v, MARKER, vec2(x, 0.0), 0.0, ONE * big, WHITE);
            let sp = v.p(vec2(x, 0.0));
            let txt = format!("{} m", d as i32);
            text_center(&txt, sp.x, sp.y + 34.0, 22, WHITE, Color::new(0.08, 0.2, 0.06, 0.7), 1.5);
            d += step;
        }
        if self.best > 0.0 {
            let x = DROP_X + self.best;
            let big = (70.0 / (1.26 * v.s)).max(1.0);
            shadow(v, x, 0.18 * big, 0.3);
            art.draw(v, FLAG, vec2(x, 0.0), 0.0, ONE * big, WHITE);
            let sp = v.p(vec2(x + 0.1 * big, 1.36 * big));
            text_ol("RECORD", sp.x, sp.y, 20.0, Color::new(1.0, 0.88, 0.2, 1.0), INK, 1.5);
        }
    }

    fn draw_explosion(&self, e: &Explosion) {
        let v = &self.view;
        let k = e.age / EXPLOSION_TIME;
        let grow = 1.0 - (1.0 - k).powi(3);
        let a = 1.0 - k;
        // lueur sur le terrain
        glow_w(v, vec2(e.pos.x, 0.0), 7.0, 0.5, Color::new(1.0, 0.7, 0.3, 0.5 * a), Color::new(1.0, 0.6, 0.2, 0.0));
        if e.age < 0.14 {
            let f = 1.0 - e.age / 0.14;
            glow_w(v, e.pos, 5.0, 5.0, Color::new(1.0, 1.0, 0.9, f), Color::new(1.0, 0.9, 0.6, 0.0));
        }
        // onde de choc
        let sp = v.p(e.pos);
        let r = v.l(0.5 + 5.5 * grow);
        ring(sp, Vec2::splat(r * 0.8), Vec2::splat(r), Color::new(1.0, 1.0, 1.0, 0.0), Color::new(1.0, 1.0, 1.0, a * 0.6));
        ring(sp, Vec2::splat(r), Vec2::splat(r * 1.04), Color::new(1.0, 1.0, 1.0, a * 0.6), Color::new(1.0, 1.0, 1.0, 0.0));
        // boule de feu qui vire a la fumee
        for (i, (dx, dy, r)) in [(0.0, 0.6, 1.0), (-0.6, 0.3, 0.75), (0.6, 0.35, 0.8), (0.0, 1.4, 0.7), (-0.35, 1.0, 0.55), (0.4, 1.05, 0.5)]
            .into_iter()
            .enumerate()
        {
            let c = e.pos + vec2(dx, dy) * (0.5 + grow) + vec2(0.0, 0.7 * k + 0.25 * k * i as f32);
            let rr = r * (0.4 + 1.6 * grow);
            // la fumee gagne du bas vers le coeur
            let s = smooth((k - 0.25 - 0.04 * i as f32) / 0.3);
            let smoke = Color::new(0.2, 0.18, 0.17, a * 0.75);
            let fire = Color::new(1.0, 0.5 - 0.2 * k, 0.05, a);
            puff(v, c, rr * 1.25, lerp_color(fire, smoke, s));
            if s < 1.0 {
                let core = Color::new(1.0, 0.92 - 0.3 * k, 0.45 * (1.0 - k), a * (1.0 - s));
                ellipse(v, c, rr * 0.6, rr * 0.6, 0.0, core);
                puff(v, c + vec2(0.1, 0.12) * rr, rr * 0.4, Color::new(1.0, 1.0, 0.8, a * (1.0 - s)));
            }
        }
        // etincelles
        for i in 0..14 {
            let ang = 0.25 + hash(i, 61) * (PI - 0.5);
            let sp0 = 6.0 + 9.0 * hash(i, 62);
            let p = e.pos + Vec2::from_angle(ang) * sp0 * grow + vec2(0.0, -3.0 * k * k);
            let d = Vec2::from_angle(ang) * 0.35 * (1.0 - k);
            seg(v, p, p - d, 0.05, Color::new(1.0, 0.9, 0.5, a));
        }
    }

    fn draw_mines(&self) {
        let (v, art) = (&self.view, &self.art);
        for m in &self.mines {
            if m.used {
                continue;
            }
            // les mines restent visibles quand la camera s'eloigne
            let big = (26.0 / (0.9 * v.s)).max(1.0);
            shadow(v, m.x, 0.62 * big, 0.35);
            art.draw(v, MINE, vec2(m.x, 0.0), 0.0, ONE * big, WHITE);
            let on = (self.time * 2.5 + m.x).fract() < 0.4;
            let led = vec2(m.x, 0.36 * big);
            if on {
                glow_w(v, led, 0.32 * big, 0.32 * big, Color::new(1.0, 0.25, 0.2, 0.75), Color::new(1.0, 0.1, 0.1, 0.0));
            }
            ellipse(v, led, 0.062 * big, 0.062 * big, 0.0, INK);
            ellipse(v, led, 0.045 * big, 0.045 * big, 0.0, if on { Color::new(1.0, 0.25, 0.2, 1.0) } else { Color::new(0.42, 0.05, 0.06, 1.0) });
            if on {
                ellipse(v, led + vec2(0.012, 0.014) * big, 0.016 * big, 0.016 * big, 0.0, Color::new(1.0, 0.85, 0.8, 1.0));
            }
        }
    }

    fn draw_decals(&self) {
        let v = &self.view;
        for d in self.decals.iter().filter(|d| d.shade < 0.0) {
            // cratere et terre brulee
            glow_w(v, vec2(d.x, -0.02), d.w * 2.4, 0.16, Color::new(0.07, 0.05, 0.03, 0.75), Color::new(0.07, 0.05, 0.03, 0.0));
            ellipse(v, vec2(d.x, 0.0), d.w, 0.085, 0.0, Color::new(0.2, 0.14, 0.09, 1.0));
            ellipse(v, vec2(d.x, -0.012), d.w * 0.8, 0.05, 0.0, Color::new(0.09, 0.06, 0.04, 1.0));
        }
        if !self.gore {
            return;
        }
        for d in self.decals.iter().filter(|d| d.shade >= 0.0) {
            let c = vec2(d.x, -0.01);
            let ry = (d.w * 0.15).max(0.012);
            ellipse(v, c, d.w, ry, 0.0, Color::new(0.33, 0.0, 0.02, 0.95));
            ellipse(v, c + vec2(0.0, ry * 0.15), d.w * 0.82, ry * 0.7, 0.0, with_alpha(blood(d.shade * 0.5), 0.95));
            if d.w > 0.12 {
                ellipse(v, c + vec2(-d.w * 0.3, ry * 0.3), d.w * 0.25, ry * 0.18, 0.0, Color::new(1.0, 0.6, 0.6, 0.35));
            }
        }
    }

    fn draw_tiger(&self) {
        let (v, art) = (&self.view, &self.art);
        let ps = pose(self.swing_t, self.time);
        let dir = Vec2::from_angle(ps.bat);
        let hands = ps.hands;

        // le corps accompagne le geste : il se ramasse a l'armement, se detend
        // d'un coup jusqu'a l'impact, puis se redresse dans l'accompagnement
        let (w, s, h) = (WINDUP_TIME, SWING_TIME, HOLD_TIME);
        let peak = (PHI_CONTACT - PHI_WIND) / (PHI_END - PHI_WIND);
        let (twist, coil, stride) = match self.swing_t {
            None => (0.0, 0.0, 0.0),
            Some(t) if t < w => {
                let k = (t / w * PI / 2.0).sin();
                (-0.2 * k, 0.08 * k, 0.4 * k)
            }
            Some(t) if t < w + s => {
                let (phi, _) = swing_angles((t - w) / s);
                let up = (phi - PHI_WIND) / (PHI_END - PHI_WIND);
                let stride = 0.4 + 0.6 * smooth((t - w) / (0.4 * s));
                if up < peak {
                    (-0.2 + 0.5 * up / peak, 0.08 * (1.0 - up / peak), stride)
                } else {
                    let k = smooth((up - peak) / (1.0 - peak));
                    (0.3 - 0.32 * k, -0.02 * k, stride)
                }
            }
            Some(t) if t < w + s + h => {
                // petit rebond en fin de geste
                let th = t - w - s;
                (-0.02 + 0.07 * (-10.0 * th).exp() * (th * 28.0).cos(), -0.02, 1.0)
            }
            Some(t) => {
                let k = 1.0 - smooth((t - w - s - h) / RETURN_TIME);
                (-0.02 * k, -0.02 * k, k)
            }
        };
        // il se ramasse des que le bengal saute
        let ready = if self.phase == Phase::Falling { smooth(self.phase_t / 0.2) } else { 0.0 };
        let swinging = matches!(self.swing_t, Some(t) if t < w + s);
        let good = self.launch.as_ref().is_some_and(|l| l.quality > 0.6);
        let face = if self.phase == Phase::Missed {
            TigerFace::Sad
        } else if good {
            TigerFace::Grin
        } else if swinging || ready > 0.5 {
            TigerFace::Effort
        } else {
            TigerFace::Neutral
        };
        // il suit le bengal des yeux
        let to = self.pos - vec2(-0.46, 2.23);
        let look = (to.y.atan2(to.x.max(0.3)) * 0.5).clamp(-0.45, 0.5);
        let tg = Tiger::new(
            art,
            v,
            self.time,
            TigerPose {
                lean: ps.lean,
                crouch: 0.035 * ready + coil + 0.03 * stride,
                twist,
                look,
                step: vec2(0.13 * stride, 0.07 * (stride * PI).sin()),
                face,
            },
        );

        shadow(v, -0.62 + ps.lean * 0.4, 0.85, 0.36);
        tg.draw_legs();
        tg.arm(true, hands, -1.0);
        tg.draw_body();
        if self.gore && self.bat_blood > 0.0 && self.launch.is_some() {
            let o = vec2(ps.lean, 0.0);
            for (dx, dy, r) in [(-0.4, 1.7, 0.05), (-0.5, 1.55, 0.03), (-0.33, 1.4, 0.04), (-0.28, 2.0, 0.03)] {
                ellipse(v, vec2(dx, dy) + o, r, r * 0.8, 0.0, blood(0.2));
                ellipse(v, vec2(dx - r * 0.2, dy + r * 0.2) + o, r * 0.35, r * 0.25, 0.0, blood(0.9));
            }
        }

        // sillage de la batte : un croissant net, vif au ras de la batte
        if let Some(t) = self.swing_t {
            const N: usize = 12;
            let none = Color::new(1.0, 1.0, 1.0, 0.0);
            let mut prev: Option<(Vec2, Vec2, Vec2, f32)> = None;
            for k in 0..=N {
                let pk = pose(Some(t - k as f32 * 0.004), self.time);
                let dk = Vec2::from_angle(pk.bat);
                let f = 1.0 - k as f32 / N as f32;
                let cur = (
                    v.p(pk.hands + dk * (BAT_LEN * 0.5)),
                    v.p(pk.hands + dk * (BAT_LEN * 0.86)),
                    v.p(pk.hands + dk * (BAT_LEN + 0.05)),
                    f * f * f * 0.95 * pk.speed.powf(0.6),
                );
                if let Some(p) = prev {
                    if p.3 > 0.02 {
                        quad4([p.0, p.1, cur.1, cur.0], [none, with_alpha(WHITE, p.3 * 0.75), with_alpha(WHITE, cur.3 * 0.75), none]);
                        quad4(
                            [p.1, p.2, cur.2, cur.1],
                            [with_alpha(WHITE, p.3 * 0.75), with_alpha(WHITE, p.3), with_alpha(WHITE, cur.3), with_alpha(WHITE, cur.3 * 0.75)],
                        );
                    }
                }
                prev = Some(cur);
            }
        }

        // batte (tenue par les mains, le pommeau depasse un peu) : elle
        // s'allonge un peu a pleine vitesse
        let side = if ps.bat.cos() < 0.0 { vec2(1.0, -1.0) } else { ONE } * vec2(1.0 + 0.1 * ps.speed, 1.0);
        art.draw(v, BAT, hands, ps.bat, side, WHITE);
        if self.gore && self.bat_blood > 0.0 {
            let a = self.bat_blood.min(1.0);
            art.draw(v, BAT_BLOOD, hands, ps.bat, side, Color::new(1.0, 1.0, 1.0, a));
            // goutte qui pend
            let drip = hands + dir * 1.0 - vec2(0.0, 0.06);
            let len = 0.06 + (self.time * 0.7).fract() * 0.08;
            seg(v, drip, drip - vec2(0.0, len), 0.028, with_alpha(blood(0.3), a));
        }

        // les deux mains sur le manche, le bras avant passe devant le corps
        tg.hand(true, hands, ps.bat);
        let hand2 = hands + dir * 0.15;
        tg.arm(false, hand2, -1.0);
        tg.hand(false, hand2, ps.bat);
    }

    fn draw_bengal(&self) {
        let (v, art) = (&self.view, &self.art);
        let t = self.time;
        let down = -PI / 2.0;
        // rebond elastique apres un choc
        let squash = (-7.0 * self.squash_t).exp() * (self.squash_t * 24.0).cos() * 0.8;
        let mut pos = self.pos;
        let (face, legs, tail, head_tilt) = match self.phase {
            Phase::Perched => {
                pos.y += 0.045 + (t * 2.4).sin() * 0.006;
                let blink = (t + 1.3) % 3.4 < 0.13;
                (
                    if blink { BengalFace::Blink } else { BengalFace::Smug },
                    [down - 0.06, down + 0.05, down + 0.04, down - 0.05],
                    BengalTail::Free { swish: (t * 3.0).sin() * 0.35, lift: 0.12 },
                    -0.14 + 0.07 * (t * 1.3).sin(),
                )
            }
            Phase::Falling => {
                let f = (t * 26.0).sin() * 0.28;
                (
                    BengalFace::Scared,
                    [down - 0.95 + f, down + 0.95 - f, down - 0.7 - f, down + 0.7 + f],
                    BengalTail::Free { swish: (t * 18.0).sin() * 0.4, lift: 0.4 },
                    0.2,
                )
            }
            Phase::Flying => {
                let f = (t * 25.0).sin() * 0.4;
                (
                    BengalFace::Ko,
                    [down - 0.5 + f, down + 0.5 + f, down - 0.3 - f, down + 0.6 - f],
                    BengalTail::Free { swish: (t * 14.0).sin() * 0.5, lift: 0.1 },
                    -0.2 + 0.15 * (t * 19.0).sin(),
                )
            }
            Phase::Sliding => (
                BengalFace::Ko,
                [down - 1.15, down + 1.15, down - 1.3, down + 1.3],
                BengalTail::Free { swish: (t * 30.0).sin() * 0.15, lift: -0.1 },
                -0.25,
            ),
            Phase::Done | Phase::Missed => {
                // derniers soubresauts
                let tw = (t * 30.0).sin() * 0.16 * (-2.5 * self.phase_t).exp();
                (
                    BengalFace::Ko,
                    [down - 1.0 + tw, down + 1.0, down - 1.2, down + 1.2 - tw],
                    BengalTail::Free { swish: tw, lift: -0.15 },
                    -0.25,
                )
            }
        };

        let hgt = (self.pos.y - CAT_R).max(0.0);
        shadow(v, self.pos.x, 0.36 / (1.0 + hgt * 0.2), 0.38 / (1.0 + hgt * 0.35));

        // filets de vitesse
        let speed = self.vel.length();
        if self.phase == Phase::Flying && speed > 16.0 {
            let d = self.vel / speed;
            let n = d.perp();
            let a = ((speed - 16.0) / 20.0).min(0.5);
            for k in [-1.0, 0.0, 1.0] {
                let p0 = self.pos - d * 0.3 + n * k * 0.11;
                let p1 = p0 - d * (speed * 0.03) * (1.0 - 0.3 * k * k);
                let c0 = Color::new(1.0, 1.0, 1.0, a);
                let c1 = Color::new(1.0, 1.0, 1.0, 0.0);
                quad4([v.p(p0 + n * 0.025), v.p(p0 - n * 0.025), v.p(p1 - n * 0.008), v.p(p1 + n * 0.008)], [c0, c0, c1, c1]);
            }
        }

        Bengal {
            pos,
            ang: self.ang,
            face,
            legs,
            tail,
            squash,
            head_tilt,
            damage: self.damage,
            gore: self.gore,
            helmet: false,
        }
        .draw(art, v);
    }

    fn draw_part(&self, p: &BodyPart) {
        let (v, art) = (&self.view, &self.art);
        let rot = Vec2::from_angle(p.ang);
        let t = |l: Vec2| p.pos + rot.rotate(l);
        let gore = self.gore;
        if p.vel == Vec2::ZERO {
            shadow(v, p.pos.x, p.r * 1.8 + 0.05, 0.25);
        }
        match p.kind {
            PartKind::Head => {
                if gore {
                    art.draw(v, GORE_CUT, t(vec2(-0.09, -0.02)), p.ang, vec2(-0.5, 0.5), WHITE);
                }
                art.draw(v, BENGAL_HEAD_KO, p.pos, p.ang, ONE, WHITE);
            }
            PartKind::TorsoFront => {
                art.draw(v, BENGAL_HALF_FRONT, t(vec2(-0.135, 0.0)), p.ang, ONE, WHITE);
                if gore {
                    art.draw(v, GORE_CUT, t(vec2(-0.135, 0.0)), p.ang, vec2(-1.0, 1.0), WHITE);
                }
            }
            PartKind::TorsoBack => {
                art.draw(v, BENGAL_HALF_BACK, t(vec2(0.135, 0.0)), p.ang, ONE, WHITE);
                if gore {
                    art.draw(v, GORE_CUT, t(vec2(0.135, 0.0)), p.ang, ONE, WHITE);
                }
            }
            PartKind::Leg => {
                if gore {
                    art.draw(v, GORE_BONE, t(vec2(-0.07, 0.0)), p.ang + PI, ONE, WHITE);
                }
                art.draw(v, BENGAL_LEG, t(vec2(-0.07, 0.0)), p.ang, ONE, WHITE);
            }
            PartKind::Tail => {
                let n = 8;
                let pts: Vec<Vec2> = (0..=n)
                    .map(|i| {
                        let k = i as f32 / n as f32;
                        t(vec2(-0.13 + 0.26 * k, (k * 4.0).sin() * 0.03))
                    })
                    .collect();
                ribbon(v, &pts, 0.055, 0.04, 0.014, |i| bengal_tail_color(i, n));
                if gore {
                    ellipse(v, pts[0], 0.03, 0.032, p.ang, INK);
                    ellipse(v, pts[0], 0.02, 0.022, p.ang, blood(0.9));
                }
            }
        }
    }

    fn draw_hud(&self) {
        let w = screen_width();
        let h = screen_height();
        let gold = Color::new(1.0, 0.85, 0.2, 1.0);

        panel(12.0, 12.0, 300.0, 112.0);
        draw_text(&format!("Distance : {:.1} m", self.distance()), 24.0, 46.0, 34.0, WHITE);
        draw_text(&format!("Record   : {:.1} m", self.best), 24.0, 76.0, 26.0, gold);
        draw_text(&format!("Hauteur  : {:.1} m", self.max_height), 24.0, 104.0, 22.0, LIGHTGRAY);

        if let Some(l) = &self.launch {
            panel(12.0, 132.0, 300.0, 76.0);
            draw_text(
                &format!("Puissance : {:.0} %   Mines : {}", l.quality * 100.0, self.mines_hit),
                24.0,
                158.0,
                22.0,
                WHITE,
            );
            draw_text(
                &format!("Angle : {:.0} deg   Vitesse : {:.0} km/h", l.angle_deg, l.speed * 3.6),
                24.0,
                182.0,
                18.0,
                LIGHTGRAY,
            );
            // jauge de puissance
            let (bx, by, bw) = (24.0, 192.0, 276.0);
            round_rect(bx, by, bw, 8.0, 4.0, Color::new(0.0, 0.0, 0.0, 0.45));
            let col = lerp_color(Color::new(0.95, 0.35, 0.2, 1.0), Color::new(0.4, 0.9, 0.35, 1.0), l.quality);
            round_rect(bx, by, (bw * l.quality).max(8.0), 8.0, 4.0, col);
        }

        if !self.history.is_empty() {
            let x = w - 200.0;
            panel(x, 12.0, 188.0, 40.0 + 24.0 * self.history.len() as f32);
            draw_text("Derniers lancers", x + 12.0, 38.0, 22.0, WHITE);
            for (i, d) in self.history.iter().enumerate() {
                let txt = if *d <= 0.0 { "rate".to_string() } else { format!("{d:.1} m") };
                let col = if i == 0 { WHITE } else { LIGHTGRAY };
                draw_text(&txt, x + 12.0, 64.0 + i as f32 * 24.0, 22.0, col);
            }
        }

        let hint = match self.phase {
            Phase::Perched => "Clic / Espace : faire sauter le bengal",
            Phase::Falling => "Clic / Espace : FRAPPER !",
            Phase::Flying | Phase::Sliding => "",
            Phase::Done | Phase::Missed if self.phase_t > if self.gore { 1.8 } else { 0.6 } => "Clic / Espace : rejouer",
            Phase::Done | Phase::Missed => "",
        };
        if !hint.is_empty() {
            let size = 30;
            let tw = measure_text(hint, None, size, 1.0).width;
            panel(w / 2.0 - tw / 2.0 - 16.0, h - 60.0, tw + 32.0, 44.0);
            draw_text(hint, w / 2.0 - tw / 2.0, h - 29.0, size as f32, WHITE);
        }

        // titre du jeu sur l'ecran de depart
        if self.phase == Phase::Perched {
            title("PAF LE BENGAL : BASEBALL", w / 2.0, 62.0 + (self.time * 2.0).sin() * 3.0, 50);
        }

        let gore_txt = if self.gore { "G : gore ON" } else { "G : gore OFF" };
        text_ol(gore_txt, w - 140.0, h - 20.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.85), Color::new(0.0, 0.0, 0.0, 0.35), 1.0);

        if self.msg_t > 0.0 {
            let a = self.msg_t.min(1.0);
            let pop = 1.0 + (2.2 - self.msg_t).clamp(0.0, 0.15) * -2.0 + 0.3;
            let size = (58.0 * pop) as u16;
            let col = if self.msg.contains("PARFAIT") || self.msg.contains("RECORD") {
                Color::new(1.0, 0.85, 0.1, a)
            } else if self.msg.contains("MANQUE") {
                Color::new(1.0, 0.3, 0.25, a)
            } else {
                Color::new(1.0, 1.0, 1.0, a)
            };
            text_center(&self.msg, w / 2.0, h * 0.3, size, col, with_alpha(INK, a * 0.9), 3.0);
        }

        if self.phase == Phase::Done {
            let txt = format!("{:.1} m", self.distance());
            text_center(&txt, w / 2.0, h * 0.45, 80, WHITE, INK, 4.0);
        }
    }
}

/// Arbre a chat geant, avec son pompon qui se balance.
fn draw_cat_tree(art: &Art, v: &View, time: f32) {
    shadow(v, 1.68, 0.95, 0.38);
    art.draw(v, CAT_TREE, Vec2::ZERO, 0.0, ONE, WHITE);
    let anchor = vec2(1.05, BRANCH_Y - 0.11);
    let a = -PI / 2.0 + (time * 2.1).sin() * 0.35;
    let ball = anchor + Vec2::from_angle(a) * 0.5;
    seg(v, anchor, ball, 0.02, INK);
    seg(v, anchor, ball, 0.01, Color::new(0.92, 0.92, 0.92, 1.0));
    art.draw(v, POMPON, ball, a + PI / 2.0, ONE, WHITE);
}

fn conf() -> Conf {
    Conf {
        window_title: "Paf le Bengal : Baseball".to_owned(),
        window_width: 1200,
        window_height: 700,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    macroquad::rand::srand(macroquad::miniquad::date::now() as u64);
    let mut game = Game::new();
    let mut infos = Infos::new("baseball", "Paf le Bengal : Baseball");
    let mut acc = 0.0;

    loop {
        let frame = get_frame_time().min(0.1);
        // panneau d'infos ouvert : jeu en pause
        if infos.update() {
            acc = 0.0;
        } else {
            if is_key_pressed(KeyCode::Escape) {
                break;
            }
            game.input();
            acc += frame;
            let mut steps = 0;
            while acc >= DT && steps < 20 {
                game.step(DT);
                acc -= DT;
                steps += 1;
            }
            game.update_camera(frame);
        }

        clear_background(BLACK);
        game.draw();
        infos.draw();
        next_frame().await;
    }
}
