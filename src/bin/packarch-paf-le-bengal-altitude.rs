//! Paf le Bengal : Altitude — Baby Kart fait tournoyer le Gremlin du Bengal par la
//! queue et l'envoie vers le ciel. On le dirige pour rebondir de pelote en pelote
//! et monter le plus haut possible.
//!
//! Commandes :
//!   Clic / Espace (maintenu) : faire tourner le bengal, relacher pour le lancer
//!   Souris / fleches         : diriger le bengal en l'air
//!   G                        : activer / desactiver le gore
//!   I / bouton i             : infos (version et nouveautes), met le jeu en pause
//!   Echap                    : quitter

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

// Lancer par la queue : la main de Baby Kart tient la queue, le bengal tourne autour.
const HAND_READY: Vec2 = Vec2::new(0.08, 2.05); // bras tendu, le bengal pend
const HAND_SPIN: Vec2 = Vec2::new(-0.3, 2.45); // main au-dessus de la tete
const HAND_REST: Vec2 = Vec2::new(0.0, 1.35); // bras redescendu apres le lancer
const TAIL_LEN: f32 = 0.75; // de la main au centre du bengal
const OMEGA_MAX: f32 = 11.0; // vitesse de rotation max (rad/s), ~1,75 tour/s
const SPIN_ACCEL: f32 = 2.5; // acceleration de depart (rad/s^2)
const SPIN_GROWTH: f32 = 0.6; // plus ca tourne vite, plus ca accelere
const RELEASE_ZONE: f32 = 35.0 * PI / 180.0; // lacher ideal : +/- 35 deg autour de la verticale
const GRIP_LIMIT: f32 = 2.2; // secondes a pleine vitesse avant que la queue lache

const CAT_R: f32 = 0.2;
const CAT_HIT: f32 = 0.3; // rayon de contact avec les pelotes (corps + pattes)

/// Fichier du record, dans ~/.local/share/packarch-paf-le-bengal/
const SAVE_FILE: &str = "record_altitude.txt";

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


// ---------------------------------------------------------------------------
// Objets du ciel
// ---------------------------------------------------------------------------

const FIELD_HALF: f32 = 6.0; // demi-largeur du terrain de jeu (m)
const SPACE_START: f32 = 90.0; // le ciel commence a virer au noir spatial
const SPACE_FULL: f32 = 140.0; // au-dela : l'espace
const MAX_VX: f32 = 7.0; // vitesse laterale max du bengal

/// Pelote de laine geante : on rebondit dessus.
struct Yarn {
    pos: Vec2,
    r: f32,
    color: Color,
    vx: f32,
    base_y: f32, // altitude autour de laquelle la pelote flotte
    bob: f32,    // amplitude du flottement vertical
    phase: f32,
    squish: f32,
    stain: f32,
    spin: f32,
}

/// Une pelote au hasard : plus on monte, plus elles bougent vite.
fn new_yarn(x: f32, y: f32, r: f32, diff: f32) -> Yarn {
    let moving = gen_range(0.0, 1.0) < 0.55 + 0.35 * diff;
    Yarn {
        pos: vec2(x, y),
        r,
        color: yarn_color(),
        vx: if moving { gen_range(0.8, 2.0 + 1.8 * diff) * rand_sign() } else { 0.0 },
        base_y: y,
        bob: gen_range(0.15, 0.5 + 0.4 * diff),
        phase: gen_range(0.0, TAU),
        squish: 0.0,
        stain: 0.0,
        spin: gen_range(0.0, TAU),
    }
}

/// Pigeon : explose au contact et donne un petit coup de pouce.
struct Bird {
    pos: Vec2,
    vx: f32,
    flap: f32,
}

/// Drone-aspirateur : casse l'elan du bengal.
struct Drone {
    pos: Vec2,
    vx: f32,
    hit_cd: f32,
}

/// Sardine doree : propulsion turbo.
struct Fish {
    pos: Vec2,
    taken: bool,
}

fn yarn_color() -> Color {
    let colors = [
        Color::new(0.85, 0.25, 0.35, 1.0),
        Color::new(0.25, 0.55, 0.85, 1.0),
        Color::new(0.95, 0.75, 0.2, 1.0),
        Color::new(0.45, 0.75, 0.35, 1.0),
        Color::new(0.65, 0.4, 0.8, 1.0),
        Color::new(0.95, 0.55, 0.25, 1.0),
    ];
    colors[gen_range(0, colors.len())]
}

fn rand_sign() -> f32 {
    if gen_range(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 }
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Perched,
    Spinning,
    Rising,
    Plunge,
    Done,
}

struct Launch {
    quality: f32,
    speed: f32,
}

struct Game {
    phase: Phase,
    phase_t: f32,
    pos: Vec2,
    vel: Vec2,
    ang: f32,
    spin: f32,
    theta: f32,    // angle du bengal autour de la main
    omega: f32,    // vitesse de rotation
    grip_t: f32,   // temps passe a pleine vitesse
    throw_t: f32,  // temps depuis le lacher
    tailless: bool,
    bat_blood: f32,
    damage: f32,
    max_height: f32,
    launch: Option<Launch>,

    particles: Vec<Particle>,
    decals: Vec<Decal>,
    pieces: Vec<Piece>,
    splats: Vec<Splat>,
    parts: Vec<BodyPart>,

    yarns: Vec<Yarn>,
    birds: Vec<Bird>,
    drones: Vec<Drone>,
    fishes: Vec<Fish>,
    next_gen_y: f32,
    combo: u32,
    bounces: u32,
    steer: f32,
    mouse_ctrl: bool,
    last_mouse: Vec2,
    cam_floor: f32,
    plunge_h0: f32,   // altitude au debut de la chute libre
    plunge_dur: f32,  // duree de la chute (s)
    plunge_off0: f32, // decalage camera/chat au debut de la chute
    space_reached: bool,

    view: View,
    trauma: f32,     // intensite de secousse (0..1), decroit
    kick: Vec2,      // recul directionnel de la camera (px)
    kick_vel: Vec2,
    punch: f32,      // petit zoom a l'impact
    paf: Option<(Vec2, f32, &'static str)>, // onomatopee (position monde, age, texte)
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

fn ready_pos() -> Vec2 {
    HAND_READY - vec2(0.0, TAIL_LEN)
}

impl Game {
    fn new() -> Self {
        let best = packarch_paf_le_bengal::load_record(SAVE_FILE);
        let mut g = Game {
            phase: Phase::Perched,
            phase_t: 0.0,
            pos: ready_pos(),
            vel: Vec2::ZERO,
            ang: 0.0,
            spin: 0.0,
            theta: -PI / 2.0,
            omega: 0.0,
            grip_t: 0.0,
            throw_t: 10.0,
            tailless: false,
            bat_blood: 0.0,
            damage: 0.0,
            max_height: 0.0,
            launch: None,
            particles: Vec::new(),
            decals: Vec::new(),
            pieces: Vec::new(),
            splats: Vec::new(),
            parts: Vec::new(),
            yarns: Vec::new(),
            birds: Vec::new(),
            drones: Vec::new(),
            fishes: Vec::new(),
            next_gen_y: 7.0,
            combo: 0,
            bounces: 0,
            steer: 0.0,
            mouse_ctrl: true,
            last_mouse: Vec2::ZERO,
            cam_floor: 0.0,
            plunge_h0: 0.0,
            plunge_dur: 1.0,
            plunge_off0: 0.0,
            space_reached: false,
            view: View {
                cam: vec2(0.0, 0.0),
                s: 90.0,
                ground_sy: 600.0,
                anchor_x: 600.0,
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
        };
        g.reset();
        g
    }

    fn reset(&mut self) {
        self.set_phase(Phase::Perched);
        self.pos = ready_pos();
        self.vel = Vec2::ZERO;
        self.ang = 0.0;
        self.spin = 0.0;
        self.theta = -PI / 2.0;
        self.omega = 0.0;
        self.grip_t = 0.0;
        self.throw_t = 10.0;
        self.tailless = false;
        self.damage = 0.0;
        self.max_height = 0.0;
        self.launch = None;
        self.new_record = false;
        self.paf = None;
        self.combo = 0;
        self.bounces = 0;
        self.cam_floor = 0.0;
        self.space_reached = false;
        self.particles.clear();
        self.splats.clear();
        self.pieces.clear();
        self.parts.clear();
        self.decals.clear();
        self.yarns.clear();
        self.birds.clear();
        self.drones.clear();
        self.fishes.clear();
        self.next_gen_y = 7.0;
        self.generate(45.0);
        self.view.cam = Vec2::ZERO;
    }

    fn set_phase(&mut self, p: Phase) {
        self.phase = p;
        self.phase_t = 0.0;
    }

    fn say(&mut self, s: &str) {
        self.msg = s.to_string();
        self.msg_t = 2.2;
    }

    /// Fabrique le ciel au fur et a mesure de la montee (de plus en plus dur).
    fn generate(&mut self, up_to: f32) {
        while self.next_gen_y < up_to {
            let y = self.next_gen_y;
            let diff = (y / 300.0).min(1.0);
            let r = 0.8 - 0.35 * diff;
            let x = gen_range(-FIELD_HALF + 0.9, FIELD_HALF - 0.9);
            self.yarns.push(new_yarn(x, y, r, diff));
            // souvent une deuxieme, parfois une troisieme pelote au meme etage
            if gen_range(0.0, 1.0) < 0.7 {
                let x2 = (x + gen_range(3.0, 7.0) * rand_sign()).clamp(-FIELD_HALF + 0.9, FIELD_HALF - 0.9);
                self.yarns.push(new_yarn(x2, y + gen_range(-0.8, 0.8), r, diff));
            }
            if gen_range(0.0, 1.0) < 0.3 {
                let x3 = gen_range(-FIELD_HALF + 0.9, FIELD_HALF - 0.9);
                self.yarns.push(new_yarn(x3, y + gen_range(-1.0, 1.0), r, diff));
            }
            if y > 12.0 && y < SPACE_START && gen_range(0.0, 1.0) < 0.22 {
                let side = rand_sign();
                self.birds.push(Bird {
                    pos: vec2(side * (FIELD_HALF + 0.5), y + gen_range(1.0, 2.0)),
                    vx: -side * gen_range(1.5, 3.0),
                    flap: gen_range(0.0, TAU),
                });
            }
            if y > 35.0 && gen_range(0.0, 1.0) < 0.10 + 0.12 * diff {
                self.drones.push(Drone {
                    pos: vec2(gen_range(-FIELD_HALF + 1.0, FIELD_HALF - 1.0), y + gen_range(1.5, 2.5)),
                    vx: gen_range(0.8, 2.0) * rand_sign(),
                    hit_cd: 0.0,
                });
            }
            if y > 15.0 && gen_range(0.0, 1.0) < 0.05 {
                self.fishes.push(Fish {
                    pos: vec2(gen_range(-FIELD_HALF + 1.0, FIELD_HALF - 1.0), y + gen_range(1.0, 2.0)),
                    taken: false,
                });
            }
            self.next_gen_y += 2.4 + 3.0 * diff + gen_range(0.0, 1.0);
        }
    }

    // ---------------------------------------------------------------- input
    fn input(&mut self) {
        if is_key_pressed(KeyCode::G) {
            self.gore = !self.gore;
        }

        // pilotage : fleches / A-D, ou la souris des qu'elle bouge
        let (mx, my) = mouse_position();
        let m = vec2(mx, my);
        if (m - self.last_mouse).length() > 2.0 {
            self.mouse_ctrl = true;
        }
        self.last_mouse = m;
        let mut dir = 0.0;
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) || is_key_down(KeyCode::Q) {
            dir -= 1.0;
        }
        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
            dir += 1.0;
        }
        if dir != 0.0 {
            self.mouse_ctrl = false;
            self.steer = dir * MAX_VX;
        } else if self.mouse_ctrl {
            let s = self.view.s * self.view.zoom;
            let wx = (m.x - self.view.anchor_x) / s + self.view.cam.x;
            self.steer = ((wx - self.pos.x) * 3.0).clamp(-MAX_VX, MAX_VX);
        } else {
            self.steer = 0.0;
        }

        let pressed = is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space);
        let held = is_mouse_button_down(MouseButton::Left) || is_key_down(KeyCode::Space);
        match self.phase {
            Phase::Perched if pressed => {
                self.set_phase(Phase::Spinning);
                self.omega = 1.5;
                self.grip_t = 0.0;
            }
            Phase::Spinning if !held => self.release(1.0),
            Phase::Done if pressed && self.phase_t > if self.gore { 1.8 } else { 0.6 } => self.reset(),
            _ => {}
        }
    }

    // ---------------------------------------------------------------- physique
    fn step(&mut self, dt: f32) {
        self.time += dt;
        self.msg_t -= dt;
        self.update_splats(dt);
        if let Some((_, age, _)) = &mut self.paf {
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
        self.bat_blood = (self.bat_blood - dt * 0.02).max(0.0);

        self.throw_t += dt;

        // le ciel s'anime
        for y in self.yarns.iter_mut() {
            y.squish *= (-7.0 * dt).exp();
            y.pos.x += y.vx * dt;
            y.pos.y = y.base_y + (self.time * 1.6 + y.phase).sin() * y.bob;
            if y.pos.x.abs() > FIELD_HALF - y.r {
                y.pos.x = y.pos.x.clamp(-FIELD_HALF + y.r, FIELD_HALF - y.r);
                y.vx = -y.vx;
            }
            y.spin += y.vx * dt / y.r * 0.5;
        }
        for b in self.birds.iter_mut() {
            b.pos.x += b.vx * dt;
            b.flap += dt * 14.0;
            if b.pos.x.abs() > FIELD_HALF + 1.5 {
                b.vx = -b.vx;
                b.pos.x = b.pos.x.clamp(-FIELD_HALF - 1.5, FIELD_HALF + 1.5);
            }
        }
        for d in self.drones.iter_mut() {
            d.pos.x += d.vx * dt;
            d.hit_cd -= dt;
            if d.pos.x.abs() > FIELD_HALF - 0.5 {
                d.pos.x = d.pos.x.clamp(-FIELD_HALF + 0.5, FIELD_HALF - 0.5);
                d.vx = -d.vx;
            }
        }

        match self.phase {
            Phase::Perched => {
                // le bengal pend par la queue et se balance
                self.theta = -PI / 2.0 + (self.time * 2.5).sin() * 0.18;
                self.pos = self.hand_pos() + Vec2::from_angle(self.theta) * TAIL_LEN;
                self.ang = self.theta + PI;
                self.vel = Vec2::ZERO;
            }
            Phase::Spinning => {
                // l'elan s'emballe : l'acceleration grandit avec la vitesse
                self.omega = (self.omega + (SPIN_ACCEL + SPIN_GROWTH * self.omega) * dt).min(OMEGA_MAX);
                self.theta += self.omega * dt;
                self.pos = self.hand_pos() + Vec2::from_angle(self.theta) * TAIL_LEN;
                self.ang = self.theta + PI;
                self.vel = Vec2::from_angle(self.theta + PI / 2.0) * self.omega * TAIL_LEN;
                if self.omega >= OMEGA_MAX {
                    self.grip_t += dt;
                    if self.grip_t > GRIP_LIMIT {
                        self.rip_tail();
                    }
                }
            }
            Phase::Rising => {
                self.vel.x += (self.steer - self.vel.x) * (1.0 - (-6.0 * dt).exp());
                self.vel.y -= G * dt;
                let sp = self.vel.length();
                self.vel -= self.vel * sp * DRAG * dt;
                let old_pos = self.pos;
                self.pos += self.vel * dt;
                if self.pos.x.abs() > FIELD_HALF {
                    self.pos.x = self.pos.x.clamp(-FIELD_HALF, FIELD_HALF);
                    self.vel.x = -self.vel.x * 0.5;
                }
                self.ang += self.spin * dt;
                self.spin *= (-1.2 * dt).exp();
                self.max_height = self.max_height.max(self.pos.y - CAT_R);
                if !self.space_reached && self.pos.y > SPACE_FULL {
                    self.space_reached = true;
                    self.say("BIENVENUE DANS L'ESPACE !");
                }

                // traine de gouttes quand le chat est bien amoche
                if self.gore && self.damage > 0.25 && gen_range(0.0, 1.0) < self.damage * 0.4 {
                    self.particles.push(Particle {
                        pos: self.pos,
                        vel: self.vel * 0.3 + vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)),
                        size: gen_range(0.02, 0.05),
                        shade: gen_range(0.0, 1.0),
                        life: 6.0,
                    });
                }

                self.collide(old_pos);
                let top = self.view.cam.y + 45.0;
                self.generate(top);

                // tombe par le bas de l'ecran : chute libre !
                let bottom = self.view.cam.y - (screen_height() - self.view.ground_sy) / self.view.s;
                if self.vel.y < 0.0 && self.view.cam.y > 1.0 && self.pos.y < bottom - 0.6 {
                    self.combo = 0;
                    self.say("CHUTE LIBRE !");
                    self.set_phase(Phase::Plunge);
                    self.plunge_h0 = self.pos.y;
                    self.plunge_dur = (0.9 + self.pos.y / 120.0).clamp(1.0, 2.6);
                    self.plunge_off0 = self.view.cam.y - self.pos.y;
                    // plus rien sous l'ecran : on ne doit pas voir le bengal traverser des objets
                    self.yarns.retain(|y| y.pos.y - y.r > bottom);
                    self.birds.retain(|b| b.pos.y > bottom);
                    self.drones.retain(|d| d.pos.y > bottom);
                    self.fishes.retain(|f| f.pos.y > bottom);
                } else if self.pos.y <= CAT_R {
                    self.ground_impact();
                }
            }
            Phase::Plunge => {
                // chute continue et acceleree, de duree bornee quelle que soit la hauteur :
                // la camera traverse tous les decors sans coupure
                self.vel.x *= (-2.0 * dt).exp();
                self.pos.x += self.vel.x * dt;
                self.ang += self.spin * dt;
                let k = (self.phase_t / self.plunge_dur).min(1.0);
                let h0 = self.plunge_h0 - CAT_R;
                self.pos.y = CAT_R + h0 * (1.0 - k * k);
                self.vel.y = -2.0 * h0 * k / self.plunge_dur;
                if k >= 1.0 {
                    self.vel.y = self.vel.y.max(-45.0); // impact violent mais borne
                    self.ground_impact();
                }
            }
            Phase::Done => {}
        }

        // menage : ce qui est loin sous la camera disparait
        let low = self.view.cam.y - 15.0;
        if self.phase == Phase::Rising {
            self.yarns.retain(|y| y.pos.y > low);
            self.birds.retain(|b| b.pos.y > low);
            self.drones.retain(|d| d.pos.y > low);
            self.fishes.retain(|f| f.pos.y > low && !f.taken);
        }
        let low_p = self.view.cam.y - 25.0;
        self.particles.retain(|p| p.pos.y > low_p || p.pos.y < 3.0);

        self.update_particles(dt);
        self.update_pieces(dt);
        self.update_parts(dt);
    }

    fn ground_impact(&mut self) {
        let impact = (-self.vel.y).max(12.0);
        self.pos.y = 0.0;
        self.splat_gore(impact);
        self.vel = Vec2::ZERO;
        self.ang = 0.0;
        self.finish();
    }

    /// Rebonds, pigeons, drones et sardines.
    fn collide(&mut self, old_pos: Vec2) {
        // Pelotes : on les traverse en montant, on rebondit dessus en descendant.
        // Test balaye entre l'ancienne et la nouvelle position pour ne rien rater,
        // avec un rayon proche de la taille dessinee du bengal.
        if self.vel.y < 0.0 {
            const SUB: usize = 6;
            'sweep: for k in 1..=SUB {
                let p = old_pos.lerp(self.pos, k as f32 / SUB as f32);
                for i in 0..self.yarns.len() {
                    let y = &self.yarns[i];
                    if p.distance(y.pos) < y.r + CAT_HIT {
                        self.pos = p;
                        self.bounce_yarn(i);
                        break 'sweep;
                    }
                }
            }
        }

        if let Some(i) = self.birds.iter().position(|b| b.pos.distance(self.pos) < 0.45) {
            let b = self.birds.remove(i);
            for _ in 0..30 {
                self.particles.push(Particle {
                    pos: b.pos + vec2(gen_range(-0.15, 0.15), gen_range(-0.1, 0.1)),
                    vel: vec2(gen_range(-3.0, 3.0), gen_range(-1.0, 3.0)),
                    size: gen_range(0.04, 0.08),
                    shade: -3.0, // plume
                    life: gen_range(1.5, 3.0),
                });
            }
            if self.gore {
                for _ in 0..40 {
                    self.particles.push(Particle {
                        pos: b.pos,
                        vel: vec2(gen_range(-5.0, 5.0), gen_range(-2.0, 6.0)),
                        size: gen_range(0.015, 0.05),
                        shade: gen_range(0.0, 1.0),
                        life: 6.0,
                    });
                }
                self.pieces.push(Piece {
                    pos: b.pos,
                    vel: vec2(gen_range(-3.0, 3.0), gen_range(1.0, 4.0)),
                    ang: 0.0,
                    spin: gen_range(-10.0, 10.0),
                    size: 0.07,
                });
            }
            self.vel.y = self.vel.y.max(0.0) + 9.0;
            self.combo += 1;
            self.add_trauma(0.35);
            self.punch = 0.05;
            self.paf = Some((b.pos, 0.0, "SPLOTCH !"));
            self.say("Pigeon en miettes !");
        }

        if let Some(i) = self
            .drones
            .iter()
            .position(|d| d.hit_cd <= 0.0 && d.pos.distance(self.pos) < 0.6)
        {
            let side = (self.pos.x - self.drones[i].pos.x).signum();
            self.drones[i].hit_cd = 1.0;
            self.squash_t = 0.0;
            self.vel.y = self.vel.y.min(-3.0);
            self.vel.x += side * 4.0;
            self.spin = gen_range(-20.0, 20.0);
            self.damage = (self.damage + 0.25).min(1.0);
            self.combo = 0;
            self.add_trauma(0.5);
            self.kick_vel += vec2(0.0, 500.0);
            self.paf = Some((self.pos, 0.0, "VRRRZZ !"));
            self.say("ASPIRE !");
            if self.gore {
                for _ in 0..50 {
                    self.particles.push(Particle {
                        pos: self.pos,
                        vel: vec2(gen_range(-4.0, 4.0), gen_range(-4.0, 3.0)),
                        size: gen_range(0.015, 0.06),
                        shade: gen_range(0.0, 1.0),
                        life: 6.0,
                    });
                }
                self.pieces.push(Piece {
                    pos: self.pos,
                    vel: vec2(gen_range(-3.0, 3.0), gen_range(-1.0, 2.0)),
                    ang: 0.0,
                    spin: gen_range(-15.0, 15.0),
                    size: 0.06,
                });
            }
        }

        if let Some(i) = self
            .fishes
            .iter()
            .position(|f| !f.taken && f.pos.distance(self.pos) < 0.5)
        {
            self.fishes[i].taken = true;
            let fp = self.fishes[i].pos;
            self.vel.y = self.vel.y.max(0.0) + 26.0;
            self.spin = -12.0;
            self.combo += 1;
            self.add_trauma(0.3);
            self.punch = 0.08;
            self.paf = Some((fp, 0.0, "MIAM !"));
            self.say("SARDINE TURBO !");
            for _ in 0..50 {
                self.particles.push(Particle {
                    pos: fp,
                    vel: Vec2::from_angle(gen_range(0.0, TAU)) * gen_range(1.0, 5.0),
                    size: gen_range(0.03, 0.07),
                    shade: -4.0, // paillette
                    life: gen_range(0.6, 1.4),
                });
            }
        }
    }

    fn bounce_yarn(&mut self, i: usize) {
        let (ypos, yr) = (self.yarns[i].pos, self.yarns[i].r);
        let d = self.pos - ypos;
        let centered = (1.0 - d.x.abs() / yr).clamp(0.0, 1.0);
        let perfect = centered > 0.75;
        self.combo += 1;
        self.bounces += 1;
        // un rebond ne freine jamais un bengal qui monte deja plus vite
        self.vel.y = self.vel.y.max(19.0 + 7.0 * centered + self.combo.min(15) as f32 * 0.7);
        self.vel.x += d.x * 2.5;
        // on repousse le bengal au-dessus de la pelote
        let n = vec2(d.x, d.y.max(0.3 * yr)).normalize_or_zero();
        self.pos = ypos + n * (yr + CAT_HIT + 0.02);
        self.spin = gen_range(-8.0, 8.0);
        self.yarns[i].squish = 1.0;
        self.squash_t = 0.0;
        self.add_trauma(if perfect { 0.3 } else { 0.15 });
        self.punch = if perfect { 0.05 } else { 0.02 };
        if perfect {
            self.paf = Some((ypos + vec2(0.0, yr), 0.0, "BOING !"));
            self.say("Rebond parfait !");
        } else if self.combo >= 3 && self.combo % 3 == 0 {
            let txt = format!("COMBO x{} !", self.combo);
            self.say(&txt);
        }
        if self.gore {
            self.yarns[i].stain = (self.yarns[i].stain + 0.3).min(1.0);
            self.damage = (self.damage + 0.03).min(1.0);
            for _ in 0..10 {
                self.particles.push(Particle {
                    pos: self.pos - vec2(0.0, CAT_R),
                    vel: vec2(gen_range(-2.5, 2.5), gen_range(-1.0, 2.5)),
                    size: gen_range(0.015, 0.04),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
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

    fn add_trauma(&mut self, x: f32) {
        self.trauma = (self.trauma + x).min(1.0);
    }

    /// Position de la main qui tient la queue.
    fn hand_pos(&self) -> Vec2 {
        match self.phase {
            Phase::Perched => HAND_READY + vec2(0.0, (self.time * 2.2).sin() * 0.015),
            Phase::Spinning => {
                // la main monte au-dessus de la tete puis decrit un petit cercle
                let k = smooth(self.phase_t / 0.25);
                HAND_READY.lerp(HAND_SPIN, k) + Vec2::from_angle(self.theta + PI) * 0.08 * k
            }
            _ => HAND_SPIN.lerp(HAND_REST, smooth(self.throw_t / 0.6)),
        }
    }

    /// Baby Kart lache la queue : le bengal part dans la direction ou il tournait.
    fn release(&mut self, factor: f32) {
        let power = self.omega / OMEGA_MAX;
        // ecart entre la direction du bengal au lacher et la verticale
        let tangent = Vec2::from_angle(self.theta + PI / 2.0);
        let dev = tangent.x.atan2(tangent.y);
        // coup de pouce : on redresse la trajectoire de moitie vers la verticale
        let dev2 = if dev.abs() <= PI / 2.0 { dev * 0.5 } else { dev - dev.signum() * PI / 4.0 };
        let dir = vec2(dev2.sin(), dev2.cos());
        let align = (1.0 - (dev.abs() - RELEASE_ZONE).max(0.0) / (PI / 2.0 - RELEASE_ZONE)).clamp(0.0, 1.0);
        let quality = (power * align).clamp(0.0, 1.0);
        let mut speed = 36.0 * (0.25 + 0.75 * power) * factor * gen_range(0.97, 1.03);
        let label = if dir.y < 0.2 {
            "Lance dans le decor..."
        } else if quality > 0.9 {
            speed *= 1.08;
            "LANCER PARFAIT !"
        } else if quality > 0.7 {
            "Joli lancer !"
        } else if quality > 0.4 {
            "Pas mal"
        } else {
            "Lancer foireux..."
        };
        self.say(label);

        self.vel = vec2(dir.x * speed * 0.6, dir.y * speed);
        self.spin = -self.omega * 1.5;
        self.throw_t = 0.0;
        self.launch = Some(Launch { quality, speed });
        self.add_trauma(0.15 + 0.3 * quality);
        self.kick_vel += vec2(dir.x, -dir.y) * (200.0 + 500.0 * quality);
        if quality > 0.6 {
            self.punch = 0.05 + 0.06 * quality;
            self.paf = Some((self.pos, 0.0, "ZIOUUU !"));
        }
        if self.gore && power > 0.7 && !self.tailless {
            // queue tiree a fond : ca saigne a la base
            for _ in 0..12 {
                self.particles.push(Particle {
                    pos: self.pos,
                    vel: self.vel * 0.2 + vec2(gen_range(-1.5, 1.5), gen_range(-1.5, 1.5)),
                    size: gen_range(0.015, 0.04),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
            self.damage = (self.damage + 0.1).min(1.0);
        }
        self.set_phase(Phase::Rising);
    }

    /// Trop tenu a pleine vitesse : la queue s'arrache et le bengal part de travers.
    fn rip_tail(&mut self) {
        let hand = self.hand_pos();
        let base = self.pos;
        let theta = self.theta;
        self.tailless = true;
        self.release(0.6);
        self.say("LA QUEUE A LACHE !");
        self.paf = Some((base, 0.0, "CRAC !"));
        self.add_trauma(0.5);
        self.parts.push(BodyPart {
            kind: PartKind::Tail,
            pos: hand.lerp(base, 0.4),
            vel: vec2(gen_range(-1.0, 1.0), gen_range(1.0, 3.0)),
            ang: theta,
            spin: gen_range(-10.0, 10.0),
            r: 0.03,
            bleed: 3.0,
        });
        if self.gore {
            self.bat_blood = 1.0;
            for _ in 0..60 {
                self.particles.push(Particle {
                    pos: base,
                    vel: self.vel * 0.2 + vec2(gen_range(-4.0, 4.0), gen_range(-2.0, 4.0)),
                    size: gen_range(0.015, 0.06),
                    shade: gen_range(0.0, 1.0),
                    life: 6.0,
                });
            }
            for _ in 0..3 {
                self.add_splat();
            }
        }
    }

    /// Le chat s'ecrase a plat : petites giclees rasantes, pas d'explosion.
    fn splat_gore(&mut self, impact: f32) {
        self.add_trauma((impact * 0.02).min(0.6));
        self.kick_vel += vec2(0.0, impact * 20.0);
        self.punch = 0.06;
        self.paf = Some((self.pos + vec2(0.0, 0.35), 0.0, "SPLAT !"));
        for _ in 0..30 {
            let side = rand_sign();
            self.particles.push(Particle {
                pos: vec2(self.pos.x + side * gen_range(0.1, 0.4), 0.04),
                vel: vec2(side * gen_range(1.0, 5.0), gen_range(0.3, 2.0)),
                size: if self.gore { gen_range(0.015, 0.05) } else { gen_range(0.05, 0.1) },
                shade: if self.gore { gen_range(0.0, 1.0) } else { -1.0 },
                life: if self.gore { 6.0 } else { gen_range(0.4, 0.9) },
            });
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
            if p.shade < -2.5 {
                // plumes et paillettes : flottent en retombant doucement
                p.vel *= 1.0 - 3.0 * dt;
                p.vel.y -= 1.2 * dt;
                p.pos += p.vel * dt;
                p.pos.x += (p.life * 6.0).sin() * 0.4 * dt;
                continue;
            }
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
        let alt = self.max_height;
        self.history_push(alt);
        if alt > self.best {
            self.best = alt;
            self.new_record = true;
            packarch_paf_le_bengal::save_record(SAVE_FILE, alt);
            self.say("NOUVEAU RECORD !");
        } else {
            self.say("Aplati comme une crepe !");
        }
        self.set_phase(Phase::Done);
    }

    fn altitude(&self) -> f32 {
        match self.phase {
            Phase::Rising | Phase::Plunge => (self.pos.y - CAT_R).max(0.0),
            _ => 0.0,
        }
    }

    // ---------------------------------------------------------------- camera
    fn update_camera(&mut self, dt: f32) {
        let w = screen_width();
        let h = screen_height();
        self.view.ground_sy = h - 90.0;
        self.view.anchor_x = w * 0.5;
        let base_s = (w / (2.0 * FIELD_HALF + 1.5)).min(h / 6.5).clamp(40.0, 140.0);
        let visible = self.view.ground_sy / base_s;

        let (target_cam, target_s, k) = match self.phase {
            Phase::Perched | Phase::Spinning => (vec2(0.0, 0.0), base_s, 5.0),
            Phase::Rising => {
                // la camera ne redescend jamais pendant la montee
                let ty = (self.pos.y - visible * 0.55).max(self.cam_floor).max(0.0);
                self.cam_floor = ty;
                (vec2(0.0, ty), base_s, 6.0)
            }
            Phase::Plunge => {
                let ty = (self.pos.y - visible * 0.3).max(0.0);
                (vec2(0.0, ty), base_s, 12.0)
            }
            Phase::Done => {
                // gros plan sur le chat, centre a l'ecran
                let s = base_s * 3.0;
                let cy = self.pos.y - (self.view.ground_sy - h * 0.68) / s;
                (vec2(self.pos.x, cy), s, 7.0)
            }
        };
        let kc = 1.0 - (-k * dt).exp();
        let ks = 1.0 - (-6.0 * dt).exp();
        self.view.cam += (target_cam - self.view.cam) * kc;
        self.view.s += (target_s - self.view.s) * ks;
        if self.phase == Phase::Plunge {
            // pendant la chute, la camera reste collee au chat (glissement doux au depart)
            let k = smooth(self.phase_t / 0.4);
            let off = self.plunge_off0 + (-visible * 0.3 - self.plunge_off0) * k;
            self.view.cam.y = (self.pos.y + off).max(0.0);
        }

        // Recul directionnel : ressort amorti
        let acc = -self.kick * 260.0 - self.kick_vel * 16.0;
        self.kick_vel += acc * dt;
        self.kick += self.kick_vel * dt;

        // Secousse "trauma" : bruit lisse proportionnel a trauma^2
        self.trauma = (self.trauma - dt * 1.4).max(0.0);
        let t = self.time;
        let tr = self.trauma * self.trauma;
        let noise = vec2(
            (t * 41.0).sin() + 0.6 * (t * 87.0 + 1.3).sin(),
            (t * 47.0 + 0.7).sin() + 0.6 * (t * 79.0 + 2.1).sin(),
        ) / 1.6;
        self.view.shake = noise * tr * 26.0 + self.kick;

        self.punch *= (-9.0 * dt).exp();
        self.view.zoom = 1.0 + self.punch;
    }

    // ---------------------------------------------------------------- rendu
    fn draw(&self) {
        let v = &self.view;
        self.draw_backdrop();
        self.draw_ruler();
        self.draw_decals();
        self.draw_tiger();
        for y in &self.yarns {
            self.draw_yarn(y);
        }
        for f in &self.fishes {
            if !f.taken {
                self.draw_fish(f);
            }
        }
        for b in &self.birds {
            self.draw_bird(b);
        }
        for d in &self.drones {
            self.draw_drone(d);
        }
        for p in &self.pieces {
            ellipse(v, p.pos, p.size + 0.014, p.size * 0.6 + 0.014, p.ang, INK);
            ellipse(v, p.pos, p.size, p.size * 0.6, p.ang, FUR);
            if self.gore {
                ellipse(v, p.pos, p.size * 0.6, p.size * 0.42, p.ang + 0.3, blood(0.4));
            }
        }
        if self.phase == Phase::Done {
            self.draw_flat_bengal();
        } else {
            self.draw_bengal();
            if matches!(self.phase, Phase::Perched | Phase::Spinning) {
                // le poing se referme par-dessus la queue
                let hand = self.hand_pos();
                let a = (self.pos - hand).to_angle();
                self.tiger().hand(false, hand, a);
            }
        }
        for p in &self.parts {
            self.draw_part(p);
        }
        for p in &self.particles {
            if p.shade < -3.5 {
                // paillette doree
                let sp = v.p(p.pos);
                let a = (p.life * 1.5).min(1.0);
                let r = v.l(p.size);
                glow(sp, r * 2.4, r * 2.4, Color::new(1.0, 0.9, 0.4, 0.5 * a), Color::new(1.0, 0.8, 0.2, 0.0));
                sparkle(sp, r * 2.2, Color::new(1.0, 1.0, 0.85, a));
                draw_circle(sp.x, sp.y, r * 0.7, Color::new(1.0, 0.88, 0.3, a));
            } else if p.shade < -2.5 {
                // plume
                let a = (p.life * 0.8).min(1.0);
                let ang = p.life * 3.0;
                ellipse(v, p.pos, p.size + 0.008, p.size * 0.35 + 0.008, ang, Color::new(0.35, 0.37, 0.45, a));
                ellipse(v, p.pos, p.size, p.size * 0.35, ang, Color::new(0.88, 0.89, 0.94, a));
                let d = Vec2::from_angle(ang) * p.size;
                seg(v, p.pos - d, p.pos + d, 0.008, Color::new(0.55, 0.57, 0.66, a));
            } else if p.shade < -1.5 {
                let k = (p.life / 0.8).clamp(0.0, 1.0);
                puff(v, p.pos, p.size * (0.6 + k) * 1.5, Color::new(1.0, 0.45 + 0.4 * k, 0.1, (k * 1.2).min(0.85)));
            } else if p.shade < 0.0 {
                let a = (p.life * 1.5).min(0.6);
                puff(v, p.pos, p.size * 1.6, Color::new(0.74, 0.67, 0.52, a));
            } else {
                blood_drop(v, p.pos, p.vel, p.size, p.shade);
            }
        }
        // fleche quand le bengal sort par le haut de l'ecran
        if matches!(self.phase, Phase::Rising) {
            let sp = v.p(self.pos);
            if sp.y < 0.0 {
                let x = sp.x.clamp(20.0, screen_width() - 20.0);
                draw_triangle(vec2(x, 4.0), vec2(x - 16.0, 31.0), vec2(x + 16.0, 31.0), INK);
                draw_triangle(vec2(x, 9.0), vec2(x - 12.0, 28.0), vec2(x + 12.0, 28.0), Color::new(1.0, 0.85, 0.2, 1.0));
                let txt = format!("{:.0} m", self.altitude());
                text_ol(&txt, x + 20.0, 27.0, 22.0, WHITE, INK, 1.5);
            }
        }
        // presentation des deux protagonistes
        let alpha = match self.phase {
            Phase::Perched => 1.0,
            Phase::Spinning => 1.0 - self.phase_t * 4.0,
            _ => 0.0,
        };
        if alpha > 0.0 {
            let bob = (self.time * 3.0).sin() * 3.0;
            let tiger_head = v.p(vec2(-0.4, 2.78)) + vec2(0.0, bob);
            let bengal_head = v.p(self.pos + vec2(0.3, 0.15)) + vec2(0.0, -bob);
            bubble(tiger_head, "Baby Kart", alpha, 0.3);
            bubble(bengal_head, "Gremlin du Bengal", alpha, 0.05);
        }
        if let Some((pos, age, txt)) = self.paf {
            burst(v.p(pos) + vec2(0.0, -10.0), age, txt);
        }
        vignette(0.3);
        for s in &self.splats {
            s.draw();
        }
        self.draw_hud();
    }

    fn draw_backdrop(&self) {
        let (v, art) = (&self.view, &self.art);
        let w = screen_width();
        let h = screen_height();
        let s = v.s * v.zoom;
        let alt = v.cam.y.max(0.0);
        let t = (alt / SPACE_FULL).clamp(0.0, 1.0);
        // 0 avant SPACE_START, 1 une fois dans l'espace
        let space = ((alt - SPACE_START) / (SPACE_FULL - SPACE_START)).clamp(0.0, 1.0);

        // ciel : du bleu vers la nuit, puis le noir de l'espace
        let top = lerp_color(Color::new(0.19, 0.44, 0.86, 1.0), Color::new(0.0, 0.0, 0.02, 1.0), t);
        let night_bottom = lerp_color(Color::new(0.1, 0.12, 0.3, 1.0), Color::new(0.01, 0.01, 0.05, 1.0), space);
        let bottom = lerp_color(Color::new(0.95, 0.96, 0.9, 1.0), night_bottom, t);
        let mid = lerp_color(Color::new(0.52, 0.76, 0.97, 1.0), lerp_color(top, bottom, 0.55), (t * 2.5).min(1.0));
        sky(top, mid, bottom, 0.55);
        // lueur chaude a l'horizon en quittant l'atmosphere
        let dusk = (1.0 - (t - 0.45).abs() / 0.3).clamp(0.0, 1.0);
        if dusk > 0.0 {
            vgrad(0.0, h * 0.45, w, h * 0.55, Color::new(1.0, 0.5, 0.3, 0.0), Color::new(1.0, 0.55, 0.3, 0.4 * dusk));
        }

        // nebuleuses (voiles colores tres doux)
        if space > 0.0 {
            let tints = [
                Color::new(0.55, 0.25, 0.75, 1.0),
                Color::new(0.2, 0.35, 0.85, 1.0),
                Color::new(0.8, 0.25, 0.5, 1.0),
            ];
            for i in 0..6 {
                let x = hash(i, 20) * w;
                let y = (hash(i, 21) * h * 1.4 + alt * 0.3).rem_euclid(h * 1.4) - h * 0.2;
                let r = 160.0 + hash(i, 22) * 240.0;
                let c = tints[i as usize % 3];
                glow(vec2(x, y), r * 1.4, r, with_alpha(c, 0.2 * space), with_alpha(c, 0.0));
                glow(vec2(x + r * 0.3, y - r * 0.2), r * 0.6, r * 0.45, Color::new(1.0, 0.8, 0.9, 0.07 * space), with_alpha(c, 0.0));
            }
        }

        // etoiles (bien plus nombreuses dans l'espace)
        if t > 0.25 {
            let a = ((t - 0.25) / 0.5).min(1.0);
            let n = 140 + (space * 180.0) as i64;
            for i in 0..n {
                let x = hash(i, 1) * w;
                let y = (hash(i, 2) * h + alt * 0.6).rem_euclid(h);
                let r = 0.8 + hash(i, 3) * 1.6;
                let tw = 0.6 + 0.4 * (self.time * 3.0 + i as f32).sin();
                let tint = hash(i, 7);
                let c = if tint < 0.1 {
                    Color::new(1.0, 0.8, 0.6, a * tw)
                } else if tint < 0.2 {
                    Color::new(0.7, 0.8, 1.0, a * tw)
                } else {
                    Color::new(1.0, 1.0, 1.0, a * tw)
                };
                draw_circle(x, y, r, c);
                if r > 2.05 {
                    // les plus brillantes scintillent en croix
                    glow(vec2(x, y), r * 4.0, r * 4.0, with_alpha(c, 0.25 * a * tw), with_alpha(c, 0.0));
                    sparkle(vec2(x, y), r * 3.5 * tw, with_alpha(c, 0.8 * a));
                }
            }
            // etoile filante de temps en temps
            let cycle = self.time / 5.0;
            let k = cycle.fract() * 4.0;
            if k < 1.0 && space > 0.3 {
                let i = cycle.floor() as i64;
                let p0 = vec2(hash(i, 90) * w, hash(i, 91) * h * 0.5);
                let d = vec2(-0.85, 0.5) * 420.0;
                let (head, tail) = (p0 + d * k, p0 + d * (k - 0.22).max(0.0));
                let n = vec2(0.5, 0.85) * 1.6;
                let c = Color::new(1.0, 1.0, 1.0, (1.0 - k) * space);
                quad4([head + n, head - n, tail, tail], [c, c, with_alpha(c, 0.0), with_alpha(c, 0.0)]);
            }
        }

        // soleil (descend quand on monte)
        let sun_y = h * 0.17 + alt * 4.0;
        if sun_y < h + 250.0 {
            sun(vec2(w * 0.82, sun_y), 44.0, self.time);
        }

        if space > 0.0 {
            let rel = alt - SPACE_START;
            // planete a anneaux, tres loin
            draw_ringed_planet(w * 0.86, 260.0 + (rel - 80.0) * 0.35, space);
            // la Lune
            draw_moon(w * 0.33, 90.0 + (rel - 80.0) * 0.5, space);
            // satellites qui passent
            for i in 0..2 {
                let span = w + 200.0;
                let x = (hash(i, 30) * span + self.time * (14.0 + 10.0 * i as f32)).rem_euclid(span) - 100.0;
                let y = h * (0.15 + 0.3 * hash(i, 31)) + rel * 0.2 - 120.0;
                draw_satellite(x, y, space);
            }
            // la station spatiale, qui derive doucement
            let span = w + 700.0;
            let sx = (w * 0.6 - self.time * 7.0).rem_euclid(span) - 350.0;
            draw_station(sx, 170.0 + (rel - 80.0) * 0.7, space, self.time);
            // la Terre, vue d'en haut : son bord courbe en bas de l'ecran
            draw_earth_limb(w, h, space, alt, self.time);
        }

        // nuages par tranches d'altitude (parallaxe verticale)
        let kinds = [CLOUD_A, CLOUD_B, CLOUD_C];
        for (depth, size, fade, salt) in [(0.55, 0.6, 0.6, 70u64), (0.75, 1.0, 0.95, 4)] {
            let cam_eff = v.cam.y * depth;
            let band = 9.0;
            let b0 = ((cam_eff - 3.0) / band).floor() as i64;
            let b1 = ((cam_eff + h / s + 3.0) / band).ceil() as i64;
            for b in b0.max(1)..=b1 {
                let alt_c = b as f32 * band;
                if alt_c > SPACE_START {
                    continue;
                }
                let a = fade * (1.0 - alt_c / SPACE_START);
                for j in 0..2 {
                    let id = b * 2 + j;
                    let drift = (self.time * 0.05 * (1.0 + hash(id, salt + 3))).rem_euclid(2.0 * FIELD_HALF + 8.0);
                    let cx = ((hash(id, salt) * 2.0 - 1.0) * (FIELD_HALF + 2.0) + drift + FIELD_HALF + 4.0)
                        .rem_euclid(2.0 * FIELD_HALF + 8.0)
                        - FIELD_HALF
                        - 4.0;
                    let cy = alt_c + hash(id, salt + 1) * band;
                    let sx = v.anchor_x + (cx - v.cam.x) * s;
                    let sy = v.ground_sy - (cy - cam_eff) * s;
                    let k = size * (0.5 + hash(id, salt + 2) * 0.6) * s / 55.0;
                    art.draw_px(kinds[id.rem_euclid(3) as usize], vec2(sx, sy), k, hash(id, salt + 4) < 0.5, Color::new(1.0, 1.0, 1.0, a));
                }
            }
        }

        // collines pres du sol
        let lift = v.cam.y * s;
        let far = Hills {
            scroll: 300.0,
            y0: v.ground_sy + lift * 0.3,
            base: 190.0,
            amp: 75.0,
            stretch: 1.7,
            seed: 0.7,
            top: Color::new(0.6, 0.73, 0.87, 1.0),
            bottom: Color::new(0.77, 0.86, 0.9, 1.0),
        };
        far.draw();
        let mid = Hills {
            scroll: 120.0,
            y0: v.ground_sy + lift * 0.45,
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
            scroll: 40.0,
            y0: v.ground_sy + lift * 0.7,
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

    /// Regle d'altitude sur le bord gauche + ligne du record.
    fn draw_ruler(&self) {
        let v = &self.view;
        let w = screen_width();
        let s = v.s * v.zoom;
        let lo = v.cam.y - (screen_height() - v.ground_sy) / s;
        let hi = v.cam.y + v.ground_sy / s;
        let mut a = (lo / 5.0).floor().max(1.0) * 5.0;
        while a < hi {
            let sy = v.p(vec2(0.0, a)).y;
            let major = (a as i32) % 10 == 0;
            let len = if major { 30.0 } else { 16.0 };
            draw_line(0.0, sy + 1.0, len, sy + 1.0, 4.0, Color::new(0.0, 0.0, 0.0, 0.25));
            draw_line(0.0, sy, len, sy, 2.0, Color::new(1.0, 1.0, 1.0, 0.8));
            if major {
                text_ol(&format!("{} m", a as i32), 36.0, sy + 6.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.9), Color::new(0.0, 0.0, 0.0, 0.3), 1.0);
            }
            a += 5.0;
        }
        if self.best > 0.0 {
            let sy = v.p(vec2(0.0, self.best + CAT_R)).y;
            if sy > -10.0 && sy < screen_height() {
                let gold = Color::new(1.0, 0.85, 0.1, 0.9);
                vgrad(0.0, sy - 14.0, w, 14.0, Color::new(1.0, 0.85, 0.1, 0.0), Color::new(1.0, 0.85, 0.1, 0.14));
                let mut x = -((self.time * 20.0) % 24.0);
                while x < w {
                    draw_line(x, sy, x + 14.0, sy, 2.5, gold);
                    x += 24.0;
                }
                text_ol(&format!("RECORD {:.0} m", self.best), w - 190.0, sy - 8.0, 22.0, gold, with_alpha(INK, 0.8), 1.5);
            }
        }
    }

    fn draw_yarn(&self, y: &Yarn) {
        let (v, art) = (&self.view, &self.art);
        let rx = y.r * (1.0 + 0.25 * y.squish);
        let ry = y.r * (1.0 - 0.3 * y.squish);
        let c = y.pos - vec2(0.0, y.r - ry);
        // fil qui pend
        let start = c + vec2(rx * 0.55, -ry * 0.7);
        let sway = (self.time * 2.0 + y.pos.y).sin() * 0.1;
        let n = 6;
        let pts: Vec<Vec2> = (0..=n)
            .map(|i| {
                let k = i as f32 / n as f32;
                start + vec2((0.2 + sway) * k * k + (k * 7.0 + self.time * 3.0).sin() * 0.015 * k, -0.42 * k)
            })
            .collect();
        ribbon(v, &pts, 0.026, 0.02, 0.012, |_| darker(y.color, 0.85));

        let scale = vec2(rx, ry) / 0.5;
        art.draw(v, YARN_BASE, c, 0.0, scale, y.color);
        art.draw(v, YARN_STRANDS, c, y.spin, Vec2::splat(rx.min(ry) / 0.5), WHITE);
        art.draw(v, YARN_GLOSS, c, 0.0, scale, WHITE);
        if self.gore && y.stain > 0.0 {
            art.draw(v, YARN_STAIN, c, 0.0, scale, Color::new(1.0, 1.0, 1.0, y.stain.min(1.0)));
        }
    }

    fn draw_bird(&self, b: &Bird) {
        let (v, art) = (&self.view, &self.art);
        let f = if b.vx >= 0.0 { 1.0 } else { -1.0 };
        let pos = b.pos + vec2(0.0, (b.flap * 0.5).sin() * 0.03);
        art.draw(v, PIGEON, pos, 0.0, vec2(f, 1.0), WHITE);
        // l'aile bat autour de l'epaule
        let a = PI - 0.2 - 0.75 * b.flap.sin();
        art.draw(v, PIGEON_WING, pos + vec2(0.0, 0.04), if f > 0.0 { a } else { -a }, vec2(f, 1.0), WHITE);
    }

    fn draw_drone(&self, d: &Drone) {
        let (v, art) = (&self.view, &self.art);
        let c = d.pos + vec2(0.0, (self.time * 5.0 + d.pos.y).sin() * 0.02);
        // tuyau d'aspiration
        let sway = (self.time * 1.5 + c.y).sin() * 0.2;
        let n = 8;
        let pts: Vec<Vec2> = (0..=n)
            .map(|i| {
                let k = i as f32 / n as f32;
                c + vec2(sway * k * k + 0.05 * (k * PI).sin(), -0.12 - 0.36 * k)
            })
            .collect();
        ribbon(v, &pts, 0.07, 0.065, 0.016, |i| {
            if i % 2 == 0 { Color::new(0.5, 0.52, 0.58, 1.0) } else { Color::new(0.4, 0.42, 0.48, 1.0) }
        });
        let nozzle = pts[n];
        art.draw(v, DRONE_NOZZLE, nozzle + vec2(0.0, 0.02), 0.0, ONE, WHITE);
        // souffle d'aspiration
        for k in 0..3 {
            let u = (self.time * 2.2 + k as f32 / 3.0).fract();
            let y = nozzle.y - 0.2 - 0.3 * (1.0 - u);
            let a = 0.3 * (1.0 - u) * u * 4.0;
            let hw = 0.06 + 0.12 * (1.0 - u);
            seg(v, vec2(nozzle.x - hw, y), vec2(nozzle.x + hw, y), 0.012, Color::new(1.0, 1.0, 1.0, a));
        }
        if d.hit_cd > 0.0 && self.gore {
            ellipse(v, nozzle + vec2(0.0, -0.14), 0.1, 0.035, 0.0, blood(0.3));
        }
        art.draw(v, DRONE, c, 0.0, ONE, WHITE);
        // oeil qui pulse, helices
        let pulse = 0.5 + 0.5 * (self.time * 6.0).sin();
        glow_w(v, c + vec2(0.0, 0.02), 0.2, 0.2, Color::new(1.0, 0.25, 0.1, 0.25 + 0.3 * pulse), Color::new(1.0, 0.2, 0.1, 0.0));
        for sx in [-0.5, 0.5] {
            let hub = c + vec2(sx, 0.285);
            let wdt = 0.06 + 0.24 * (self.time * 40.0 + sx).sin().abs();
            ellipse(v, hub, 0.3, 0.03, 0.0, Color::new(0.85, 0.87, 0.92, 0.22));
            ellipse(v, hub, wdt, 0.022, 0.0, Color::new(0.9, 0.9, 0.95, 0.75));
        }
    }

    fn draw_fish(&self, f: &Fish) {
        let (v, art) = (&self.view, &self.art);
        let c = f.pos + vec2(0.0, (self.time * 4.0 + f.pos.x).sin() * 0.08);
        let pulse = 0.5 + 0.5 * (self.time * 5.0).sin();
        glow_w(v, c, 0.6 + 0.1 * pulse, 0.6 + 0.1 * pulse, Color::new(1.0, 0.92, 0.45, 0.55), Color::new(1.0, 0.85, 0.3, 0.0));
        art.draw(v, FISH, c, (self.time * 6.0 + f.pos.x).sin() * 0.12, ONE, WHITE);
        for k in 0..3 {
            let a = self.time * 2.0 + k as f32 * 2.1;
            let p = c + Vec2::from_angle(a) * 0.42;
            let tw = (self.time * 8.0 + k as f32).sin().abs();
            sparkle(v.p(p), v.l(0.03 + 0.06 * tw), Color::new(1.0, 1.0, 0.85, 0.95));
        }
    }

    fn draw_decals(&self) {
        let v = &self.view;
        if !self.gore {
            return;
        }
        for d in self.decals.iter().filter(|d| d.shade >= 0.0) {
            let c = vec2(d.x, -0.01);
            let ry = (d.w * 0.15).max(0.012);
            ellipse(v, c, d.w, ry, 0.0, Color::new(0.33, 0.0, 0.02, 0.95));
            ellipse(v, c + vec2(0.0, ry * 0.15), d.w * 0.82, ry * 0.7, 0.0, with_alpha(blood(d.shade * 0.5), 0.95));
        }
    }

    /// Le pantin de Baby Kart dans sa pose du moment.
    fn tiger(&self) -> Tiger<'_> {
        let power = if self.phase == Phase::Spinning { self.omega / OMEGA_MAX } else { 0.0 };
        let (lean, twist, crouch) = match self.phase {
            // il fait contrepoids au bengal qui tourne
            Phase::Spinning => {
                let k = smooth(self.phase_t / 0.25);
                let c = self.theta.cos();
                (-0.07 * power * c, -0.06 * power * c, 0.03 * k + 0.03 * power * (0.5 + 0.5 * (self.theta * 2.0).sin()))
            }
            Phase::Perched => (0.0, 0.0, 0.0),
            // accompagnement du lancer, puis il se redresse
            _ => {
                let k = (self.throw_t / 0.7).clamp(0.0, 1.0);
                let swing = (k * PI).sin() * (1.0 - k);
                (0.1 * swing, 0.25 * swing, 0.05 * swing)
            }
        };
        let good = self.launch.as_ref().is_some_and(|l| l.quality > 0.6);
        let face = if self.phase == Phase::Spinning {
            TigerFace::Effort
        } else if self.tailless {
            TigerFace::Sad
        } else if good {
            TigerFace::Grin
        } else {
            TigerFace::Neutral
        };
        let to = self.pos - vec2(-0.46, 2.23);
        let look = if self.phase == Phase::Spinning { 0.12 } else { (to.y.atan2(to.x.abs().max(0.3)) * 0.5).clamp(-0.4, 0.5) };
        Tiger::new(
            &self.art,
            &self.view,
            self.time,
            TigerPose { lean, crouch, twist, look, step: Vec2::ZERO, face },
        )
    }

    fn draw_tiger(&self) {
        let v = &self.view;
        let hand = self.hand_pos();
        let tg = self.tiger();
        shadow(v, -0.62, 0.85, 0.36);
        tg.draw_legs();
        // bras arriere : poing sur la hanche
        let hip = tg.shoulder_back + vec2(-0.2, -0.5);
        tg.arm(true, hip, 1.0);
        tg.hand(true, hip, 0.0);
        tg.draw_body();
        if self.gore && self.bat_blood > 0.0 && self.launch.is_some() {
            for (dx, dy, r) in [(-0.4, 1.7, 0.05), (-0.5, 1.55, 0.03), (-0.33, 1.4, 0.04), (-0.28, 2.0, 0.03)] {
                ellipse(v, vec2(dx, dy), r, r * 0.8, 0.0, blood(0.2));
            }
        }
        // bras avant : tient le bengal par la queue
        tg.arm(false, hand, -1.0);
        tg.hand(false, hand, (self.pos - hand).to_angle());

        // cercles de vitesse quand il fait tournoyer le bengal
        if self.phase == Phase::Spinning {
            let power = self.omega / OMEGA_MAX;
            let c = v.p(hand);
            let r = v.l(TAIL_LEN);
            // sillage derriere le bengal
            const N: usize = 14;
            for k in 0..N {
                let a0 = self.theta - (k as f32) * 0.11 * (0.5 + power);
                let a1 = self.theta - (k as f32 + 1.0) * 0.11 * (0.5 + power);
                let (f0, f1) = (1.0 - k as f32 / N as f32, 1.0 - (k + 1) as f32 / N as f32);
                let (d0, d1) = (vec2(a0.cos(), -a0.sin()), vec2(a1.cos(), -a1.sin()));
                let col = |f: f32| Color::new(1.0, 1.0, 1.0, 0.3 * power * f);
                let none = Color::new(1.0, 1.0, 1.0, 0.0);
                quad4([c + d0 * r * 0.72, c + d0 * r * 1.22, c + d1 * r * 1.22, c + d1 * r * 0.72], [none, col(f0), col(f1), none]);
            }
            // zone de lacher : arc vert a droite du cercle, qui s'allume quand le bengal y passe
            let th = (self.theta + PI).rem_euclid(TAU) - PI;
            let inside = th.abs() < RELEASE_ZONE;
            let col = if inside { Color::new(0.45, 1.0, 0.45, 1.0) } else { Color::new(0.3, 0.9, 0.3, 0.7) };
            let rad = TAIL_LEN + 0.14;
            const M: usize = 14;
            let pts: Vec<Vec2> = (0..=M)
                .map(|k| hand + Vec2::from_angle(-RELEASE_ZONE + 2.0 * RELEASE_ZONE * k as f32 / M as f32) * rad)
                .collect();
            if inside {
                for p in pts.iter().step_by(2) {
                    glow_w(v, *p, 0.22, 0.22, Color::new(0.4, 1.0, 0.4, 0.35), Color::new(0.4, 1.0, 0.4, 0.0));
                }
            }
            let wdt = if inside { 0.15 } else { 0.1 };
            ribbon(v, &pts, wdt, wdt, 0.02, |_| col);
            // pointe de fleche : le sens du lacher
            let tip = hand + Vec2::from_angle(RELEASE_ZONE) * rad;
            let d = Vec2::from_angle(RELEASE_ZONE + PI / 2.0);
            tri(v, tip + d * 0.22, tip + d.perp() * 0.13, tip - d.perp() * 0.13, INK);
            tri(v, tip + d * 0.17, tip + d.perp() * 0.09 + d * 0.01, tip - d.perp() * 0.09 + d * 0.01, col);
        }
    }

    fn draw_bengal(&self) {
        let (v, art) = (&self.view, &self.art);
        let t = self.time;
        let down = -PI / 2.0;
        let squash = (-7.0 * self.squash_t).exp() * (self.squash_t * 24.0).cos() * 0.8;
        let toward = |world: f32, spread: f32, wob: f32| {
            let a = leg_toward(self.ang, world);
            [a - spread + wob, a + spread - wob, a - spread * 0.6 - wob, a + spread * 0.6 + wob]
        };
        let (face, legs, head_tilt) = match self.phase {
            // pendu par la queue : les pattes pendent vers le sol
            Phase::Perched => {
                let blink = (t + 1.3) % 3.4 < 0.13;
                (
                    if blink { BengalFace::Blink } else { BengalFace::Calm },
                    toward(down + (t * 2.5).sin() * 0.15, 0.3, (t * 2.5).cos() * 0.08),
                    -0.2,
                )
            }
            // en rotation : tout est plaque vers l'exterieur
            Phase::Spinning => {
                let power = self.omega / OMEGA_MAX;
                let world = down + (self.theta - down) * smooth(power * 3.0);
                (
                    if power > 0.55 { BengalFace::Ko } else { BengalFace::Scared },
                    toward(world, 0.35 - 0.2 * power, (t * 30.0).sin() * 0.12),
                    0.25 * power,
                )
            }
            Phase::Rising => {
                let f = (t * 25.0).sin() * 0.4;
                let falling = self.vel.y < -2.0;
                (
                    if falling { BengalFace::Scared } else { BengalFace::Ko },
                    [down - 0.5 + f, down + 0.5 + f, down - 0.3 - f, down + 0.6 - f],
                    -0.2 + 0.15 * (t * 19.0).sin(),
                )
            }
            // chute libre : les pattes sont aspirees vers le haut
            _ => (BengalFace::Scared, toward(PI / 2.0, 0.55, (t * 34.0).sin() * 0.25), 0.3),
        };
        let tail = if matches!(self.phase, Phase::Perched | Phase::Spinning) {
            BengalTail::Held(self.hand_pos())
        } else if self.tailless {
            BengalTail::Torn
        } else {
            BengalTail::Free { swish: (t * 14.0).sin() * 0.5, lift: 0.1 }
        };

        if self.pos.y < 6.0 {
            let hgt = (self.pos.y - CAT_R).max(0.0);
            shadow(v, self.pos.x, 0.36 / (1.0 + hgt * 0.2), 0.38 / (1.0 + hgt * 0.35));
        }
        // filets de vitesse
        let speed = self.vel.length();
        if matches!(self.phase, Phase::Rising | Phase::Plunge) && speed > 14.0 {
            let d = self.vel / speed;
            let n = d.perp();
            let a = ((speed - 14.0) / 20.0).min(0.5);
            for k in [-1.0, 0.0, 1.0] {
                let p0 = self.pos - d * 0.3 + n * k * 0.13;
                let p1 = p0 - d * (speed * 0.035) * (1.0 - 0.3 * k * k);
                let c0 = Color::new(1.0, 1.0, 1.0, a);
                let c1 = Color::new(1.0, 1.0, 1.0, 0.0);
                quad4([v.p(p0 + n * 0.025), v.p(p0 - n * 0.025), v.p(p1 - n * 0.008), v.p(p1 + n * 0.008)], [c0, c0, c1, c1]);
            }
        }

        Bengal {
            pos: self.pos,
            ang: self.ang,
            face,
            legs,
            tail,
            squash,
            head_tilt,
            damage: self.damage,
            gore: self.gore,
            // casque-bocal d'astronaute dans l'espace
            helmet: self.pos.y > SPACE_FULL && matches!(self.phase, Phase::Rising | Phase::Plunge),
        }
        .draw(art, v);
    }

    /// Le bengal aplati au sol comme une crepe (avec un petit effet gelee).
    fn draw_flat_bengal(&self) {
        let (v, art) = (&self.view, &self.art);
        let t = self.phase_t;
        let f = smooth(t / 0.1);
        let wob = 1.0 + 0.35 * (-6.0 * t).exp() * (t * 32.0).sin();
        let scale = vec2((0.6 + 0.4 * f) / wob.sqrt(), (2.0 - f) * wob);
        let x = self.pos.x;

        // flaque de sang qui s'etale doucement
        if self.gore {
            let k = 1.0 - (-1.2 * t).exp();
            ellipse(v, vec2(x, -0.012), 0.36 + 0.75 * k, 0.03 + 0.05 * k, 0.0, Color::new(0.33, 0.0, 0.02, 1.0));
            ellipse(v, vec2(x, -0.005), 0.3 + 0.7 * k, 0.022 + 0.04 * k, 0.0, blood(0.2));
            ellipse(v, vec2(x - 0.25 * k, 0.005), 0.12 + 0.2 * k, 0.006 + 0.01 * k, 0.0, Color::new(1.0, 0.6, 0.6, 0.35));
        } else {
            shadow(v, x, 0.7, 0.3);
        }
        // queue a plat (ou moignon)
        let root = vec2(x + 0.44 * scale.x, 0.045);
        if !self.tailless {
            let n = 8;
            let pts: Vec<Vec2> = (0..=n)
                .map(|i| {
                    let k = i as f32 / n as f32;
                    root + vec2((0.08 + 0.4 * f) * k, -0.02 * k + (k * 5.0).sin() * 0.012)
                })
                .collect();
            ribbon(v, &pts, 0.05, 0.035, 0.014, |i| bengal_tail_color(i, n));
        } else if self.gore {
            art.draw(v, GORE_CUT, root, 0.0, vec2(0.3, 0.25), WHITE);
        }
        art.draw(v, BENGAL_FLAT, vec2(x, 0.0), 0.0, scale, WHITE);
        if self.gore {
            art.draw(v, WOUND, vec2(x + 0.06, 0.08 * scale.y), 0.0, vec2(1.6, 0.7), WHITE);
        }
    }

    fn draw_part(&self, p: &BodyPart) {
        let v = &self.view;
        let rot = Vec2::from_angle(p.ang);
        match p.kind {
            PartKind::Tail => {
                let n = 8;
                let pts: Vec<Vec2> = (0..=n)
                    .map(|i| {
                        let k = i as f32 / n as f32;
                        p.pos + rot.rotate(vec2(-0.13 + 0.26 * k, (k * 4.0).sin() * 0.03))
                    })
                    .collect();
                ribbon(v, &pts, 0.055, 0.04, 0.014, |i| bengal_tail_color(i, n));
                if self.gore {
                    ellipse(v, pts[0], 0.03, 0.032, p.ang, INK);
                    ellipse(v, pts[0], 0.02, 0.022, p.ang, blood(0.9));
                }
            }
        }
    }

    fn draw_hud(&self) {
        let w = screen_width();
        let h = screen_height();

        panel(12.0, 12.0, 300.0, 140.0);
        draw_text(&format!("Altitude : {:.1} m", self.altitude()), 24.0, 46.0, 34.0, WHITE);
        draw_text(&format!("Max      : {:.1} m", self.max_height), 24.0, 76.0, 26.0, WHITE);
        draw_text(&format!("Record   : {:.1} m", self.best), 24.0, 104.0, 24.0, Color::new(1.0, 0.85, 0.2, 1.0));
        let combo = if self.combo >= 2 { format!("   Combo x{}", self.combo) } else { String::new() };
        draw_text(&format!("Rebonds : {}{}", self.bounces, combo), 24.0, 134.0, 22.0, LIGHTGRAY);

        if let Some(l) = &self.launch {
            panel(12.0, 160.0, 300.0, 34.0);
            draw_text(
                &format!("Lancer : {:.0} %   {:.0} km/h", l.quality * 100.0, l.speed * 3.6),
                24.0,
                184.0,
                20.0,
                LIGHTGRAY,
            );
        }

        if !self.history.is_empty() {
            let x = w - 200.0;
            panel(x, 12.0, 188.0, 40.0 + 24.0 * self.history.len() as f32);
            draw_text("Derniers lancers", x + 12.0, 38.0, 22.0, WHITE);
            for (i, d) in self.history.iter().enumerate() {
                let txt = if *d <= 0.0 { "rate".to_string() } else { format!("{d:.1} m") };
                draw_text(&txt, x + 12.0, 64.0 + i as f32 * 24.0, 22.0, if i == 0 { WHITE } else { LIGHTGRAY });
            }
        }

        let hint = match self.phase {
            Phase::Perched => "Maintiens clic / Espace : faire tourner le bengal",
            Phase::Spinning => "Relache au bon moment pour le lancer !",
            Phase::Rising if self.phase_t < 3.0 => "Souris ou fleches : diriger le bengal",
            Phase::Rising | Phase::Plunge => "",
            Phase::Done if self.phase_t > if self.gore { 1.8 } else { 0.6 } => "Clic / Espace : rejouer",
            Phase::Done => "",
        };
        if !hint.is_empty() {
            let size = 30;
            let tw = measure_text(hint, None, size, 1.0).width;
            panel(w / 2.0 - tw / 2.0 - 16.0, h - 60.0, tw + 32.0, 44.0);
            draw_text(hint, w / 2.0 - tw / 2.0, h - 29.0, size as f32, WHITE);
        }

        // jauge d'elan pendant la rotation
        if self.phase == Phase::Spinning {
            let power = self.omega / OMEGA_MAX;
            let bw = 320.0;
            let bx = w / 2.0 - bw / 2.0;
            let by = h - 106.0;
            panel(bx - 6.0, by - 6.0, bw + 12.0, 34.0);
            let blink = self.grip_t > 0.0 && (self.time * 10.0).sin() > 0.0;
            let col = if blink {
                Color::new(1.0, 0.2, 0.15, 1.0)
            } else {
                lerp_color(Color::new(0.3, 0.8, 0.3, 1.0), Color::new(1.0, 0.7, 0.1, 1.0), power)
            };
            round_rect(bx, by, (bw * power).max(12.0), 22.0, 6.0, col);
            vgrad(bx + 4.0, by + 2.0, (bw * power - 8.0).max(0.0), 8.0, Color::new(1.0, 1.0, 1.0, 0.35), Color::new(1.0, 1.0, 1.0, 0.0));
            text_ol("ELAN", bx + 10.0, by + 17.0, 20.0, WHITE, Color::new(0.0, 0.0, 0.0, 0.5), 1.0);
            if self.grip_t > GRIP_LIMIT * 0.45 {
                text_center("La queue va lacher !", w / 2.0, by - 14.0, 26, Color::new(1.0, 0.35, 0.25, 1.0), INK, 2.0);
            }
        }

        // titre du jeu sur l'ecran de depart
        if self.phase == Phase::Perched {
            let y = 66.0 + (self.time * 2.0).sin() * 3.0;
            title("PAF LE BENGAL", w / 2.0 + 60.0, y, 64);
            title("ALTITUDE", w / 2.0 + 60.0, y + 44.0, 40);
        }

        let gore_txt = if self.gore { "G : gore ON" } else { "G : gore OFF" };
        text_ol(gore_txt, w - 140.0, h - 20.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.85), Color::new(0.0, 0.0, 0.0, 0.35), 1.0);

        if self.msg_t > 0.0 {
            let a = self.msg_t.min(1.0);
            let pop = 1.0 + (2.2 - self.msg_t).clamp(0.0, 0.15) * -2.0 + 0.3;
            let size = (58.0 * pop) as u16;
            let col = if self.msg.contains("PARFAIT") || self.msg.contains("RECORD") || self.msg.contains("parfait") {
                Color::new(1.0, 0.85, 0.1, a)
            } else if self.msg.contains("MANQUE") || self.msg.contains("ASPIRE") || self.msg.contains("CHUTE") {
                Color::new(1.0, 0.3, 0.25, a)
            } else {
                Color::new(1.0, 1.0, 1.0, a)
            };
            text_center(&self.msg, w / 2.0, h * 0.3, size, col, with_alpha(INK, a * 0.9), 3.0);
        }

        if self.phase == Phase::Done {
            let txt = format!("{:.1} m", self.max_height);
            text_center(&txt, w / 2.0, h * 0.45, 80, WHITE, INK, 4.0);
        }
    }
}

/// Scintillement en croix (coordonnees ecran).
fn sparkle(c: Vec2, r: f32, col: Color) {
    let none = with_alpha(col, 0.0);
    for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
        let n = d.perp() * (r * 0.14).max(0.6);
        quad4([c + d * r, c + n, c - d * r, c - n], [none, col, none, col]);
    }
}

// ---------------------------------------------------------------------------
// Decor spatial (coordonnees ecran)
// ---------------------------------------------------------------------------

/// Disque bien rond, meme en grand (draw_circle n'a que 20 cotes).
fn disc(x: f32, y: f32, r: f32, c: Color) {
    let sides = (r * 0.5).clamp(24.0, 255.0) as u8;
    draw_poly(x, y, sides, r, 0.0, c);
}

fn draw_moon(x: f32, y: f32, a: f32) {
    if y < -100.0 || y > screen_height() + 100.0 {
        return;
    }
    let r = 52.0;
    disc(x, y, r + 10.0, Color::new(0.9, 0.9, 0.85, 0.08 * a)); // halo
    disc(x, y, r, Color::new(0.82, 0.82, 0.78, a));
    for (dx, dy, cr) in [(-18.0, -12.0, 11.0), (14.0, 8.0, 15.0), (-6.0, 22.0, 7.0), (22.0, -20.0, 6.0), (-26.0, 12.0, 5.0)] {
        disc(x + dx, y + dy, cr, Color::new(0.62, 0.62, 0.6, a));
        disc(x + dx + 1.5, y + dy + 1.5, cr * 0.75, Color::new(0.7, 0.7, 0.67, a));
    }
    // cote nuit
    disc(x + 22.0, y - 6.0, r * 0.95, Color::new(0.0, 0.0, 0.03, 0.45 * a));
}

fn draw_ringed_planet(x: f32, y: f32, a: f32) {
    if y < -100.0 || y > screen_height() + 100.0 {
        return;
    }
    let r = 30.0;
    let ring = |front: bool| {
        const N: usize = 48;
        let rot = Vec2::from_angle(-0.35);
        for k in 0..N {
            let a0 = k as f32 / N as f32 * TAU;
            let a1 = (k + 1) as f32 / N as f32 * TAU;
            let is_front = a0.sin() > 0.0;
            if is_front != front {
                continue;
            }
            let p0 = rot.rotate(vec2(a0.cos() * 62.0, a0.sin() * 14.0));
            let p1 = rot.rotate(vec2(a1.cos() * 62.0, a1.sin() * 14.0));
            draw_line(x + p0.x, y + p0.y, x + p1.x, y + p1.y, 5.0, Color::new(0.85, 0.75, 0.55, 0.8 * a));
        }
    };
    ring(false);
    disc(x, y, r, Color::new(0.85, 0.62, 0.35, a));
    draw_rectangle(x - r * 0.9, y - 8.0, r * 1.8, 5.0, Color::new(0.75, 0.5, 0.28, a));
    draw_rectangle(x - r * 0.8, y + 6.0, r * 1.6, 4.0, Color::new(0.92, 0.75, 0.5, a));
    disc(x + 10.0, y - 4.0, r * 0.9, Color::new(0.0, 0.0, 0.03, 0.35 * a));
    ring(true);
}

fn draw_satellite(x: f32, y: f32, a: f32) {
    let gold = Color::new(0.9, 0.72, 0.3, a);
    let panel = Color::new(0.15, 0.25, 0.55, a);
    draw_rectangle(x - 7.0, y - 5.0, 14.0, 10.0, gold);
    draw_rectangle(x - 32.0, y - 4.0, 22.0, 8.0, panel);
    draw_rectangle(x + 10.0, y - 4.0, 22.0, 8.0, panel);
    draw_line(x - 10.0, y, x - 7.0, y, 1.5, Color::new(0.7, 0.7, 0.7, a));
    draw_line(x + 7.0, y, x + 10.0, y, 1.5, Color::new(0.7, 0.7, 0.7, a));
    draw_line(x, y - 5.0, x + 4.0, y - 12.0, 1.0, Color::new(0.8, 0.8, 0.8, a));
}

/// Station spatiale : poutre centrale, ailes de panneaux solaires, modules et radiateurs.
fn draw_station(x: f32, y: f32, a: f32, time: f32) {
    if y < -200.0 || y > screen_height() + 200.0 {
        return;
    }
    let truss = Color::new(0.72, 0.72, 0.75, a);
    let truss_dark = Color::new(0.45, 0.45, 0.5, a);
    let panel = Color::new(0.12, 0.2, 0.48, a);
    let panel_line = Color::new(0.3, 0.42, 0.75, a);
    let module = Color::new(0.88, 0.88, 0.86, a);
    let module_dark = Color::new(0.65, 0.65, 0.63, a);

    // panneaux solaires (derriere la poutre)
    for px in [-170.0, -120.0, 120.0, 170.0] {
        for side in [-1.0, 1.0] {
            let top = if side < 0.0 { y - 128.0 } else { y + 8.0 };
            draw_rectangle(x + px - 20.0, top, 40.0, 120.0, panel);
            for k in 1..8 {
                let ly = top + k as f32 * 15.0;
                draw_line(x + px - 20.0, ly, x + px + 20.0, ly, 1.0, panel_line);
            }
            draw_line(x + px, top, x + px, top + 120.0, 1.0, panel_line);
            draw_line(x + px, y, x + px, if side < 0.0 { top + 120.0 } else { top }, 2.0, truss_dark);
        }
    }
    // poutre principale en treillis
    draw_rectangle(x - 200.0, y - 6.0, 400.0, 12.0, truss);
    let mut tx = x - 200.0;
    while tx < x + 200.0 {
        draw_line(tx, y - 6.0, tx + 12.0, y + 6.0, 1.0, truss_dark);
        tx += 12.0;
    }
    // radiateurs
    for rx in [-60.0, 60.0] {
        draw_triangle(vec2(x + rx - 6.0, y + 6.0), vec2(x + rx + 6.0, y + 6.0), vec2(x + rx + 30.0, y + 60.0), module);
    }
    // modules pressurises
    draw_rectangle(x - 70.0, y + 6.0, 140.0, 24.0, module);
    disc(x - 70.0, y + 18.0, 12.0, module);
    disc(x + 70.0, y + 18.0, 12.0, module);
    draw_line(x - 70.0, y + 24.0, x + 70.0, y + 24.0, 1.5, module_dark);
    draw_rectangle(x - 12.0, y - 60.0, 24.0, 66.0, module);
    disc(x, y - 60.0, 12.0, module);
    disc(x, y + 18.0, 16.0, module_dark);
    for wx in [-45.0, -20.0, 25.0, 50.0] {
        disc(x + wx, y + 18.0, 3.0, Color::new(0.2, 0.3, 0.5, a));
    }
    // feux clignotants
    let on = (time * 1.5).fract() < 0.15;
    if on {
        disc(x - 200.0, y, 4.0, Color::new(1.0, 0.2, 0.2, a));
        disc(x + 200.0, y, 4.0, Color::new(0.2, 1.0, 0.3, a));
    }
}

/// Bord de la Terre en bas de l'ecran : ocean, continents, nuages et atmosphere.
/// La Terre vue de l'espace : d'abord son bord courbe en bas de l'ecran, puis,
/// plus le bengal monte, un globe entier de plus en plus petit.
fn draw_earth_limb(w: f32, h: f32, a: f32, alt: f32, time: f32) {
    let r0 = w * 2.6;
    let extra = (alt - SPACE_FULL).max(0.0);
    let r = r0 / (1.0 + extra / 40.0);
    // 0 = simple bord de planete, 1 = petit globe
    let s = (1.0 - r / r0).clamp(0.0, 1.0);
    let rise = 40.0 + 110.0 * a;
    // le haut du globe remonte un peu pour qu'on finisse par le voir en entier
    let top = h - rise - (extra * 0.6).min(h * 0.35);
    let c = vec2(w * 0.5, top + r);

    // atmosphere, ocean
    disc(c.x, c.y, r + 22.0 * (1.0 - 0.6 * s), Color::new(0.45, 0.7, 1.0, 0.18 * a));
    disc(c.x, c.y, r + 9.0 * (1.0 - 0.5 * s), Color::new(0.55, 0.8, 1.0, 0.35 * a));
    disc(c.x, c.y, r, Color::new(0.1, 0.28, 0.62, a));

    // continents et nuages : serres pres du bord au debut, repartis sur le globe ensuite
    let span = 0.385 + (1.25 - 0.385) * s;
    let drift = time * 0.004 + alt * 0.0002;
    for k in 0..16 {
        let base = (k as f32 + 0.5) / 16.0; // 0..1
        let u = (base + drift).rem_euclid(1.0);
        let ang = -PI / 2.0 + (u * 2.0 - 1.0) * span;
        let depth = (45.0 + 20.0 * hash(k, 40)) * (1.0 - s) + r * (0.12 + 0.55 * hash(k, 40)) * s;
        let dist = (r - depth).max(0.0);
        let p = c + Vec2::from_angle(ang) * dist;
        let land = hash(k, 41) < 0.5;
        let col = if land {
            Color::new(0.3, 0.52, 0.28, a)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.55 * a)
        };
        let mut ry = (10.0 + 8.0 * hash(k, 43)) * (1.0 - s) + r * (0.06 + 0.06 * hash(k, 43)) * s;
        let mut rx = (50.0 + 70.0 * hash(k, 42)) * (1.0 - s) + r * (0.15 + 0.2 * hash(k, 42)) * s;
        // on reste a l'interieur du globe
        ry = ry.min((r - dist) * 0.9);
        let max_rx = ((r - ry).max(0.0).powi(2) - dist * dist).max(0.0).sqrt();
        rx = rx.min(max_rx);
        if rx > 1.0 && ry > 0.5 {
            draw_ellipse(p.x, p.y, rx, ry, (ang + PI / 2.0).to_degrees(), col);
        }
    }
    // reflet de lumiere sur le globe quand il devient petit
    if s > 0.3 {
        disc(c.x - r * 0.3, c.y - r * 0.3, r * 0.5, Color::new(1.0, 1.0, 1.0, 0.07 * a * s));
    }
}

fn conf() -> Conf {
    Conf {
        window_title: "Paf le Bengal : Altitude".to_owned(),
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
    let mut infos = Infos::new("altitude", "Paf le Bengal : Altitude");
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
