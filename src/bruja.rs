//! La Gunwitch. Hay un solo esqueleto en movimiento; cada dibujo tiene el suyo y se deforma hasta calzar con él
//! (morfología de Beier-Neely), así que al pasar de un dibujo a otro las partes coinciden y el giro es continuo.
use std::f32::consts::{PI, TAU};
use tiny_skia::*;

pub const LADO: f32 = 380.0;
pub const CENTRO: f32 = LADO / 2.0;
const TAM: f32 = 0.5; // del dibujo a píxeles lógicos: unos 100 px de alto
const CUADRO: usize = 256;
const EJE: (f32, f32) = (128., 118.); // centro del cuerpo dentro de cada cuadro

type P = [f32; 2];
type Hueso = [P; 2]; // raíz y punta, desde el eje
type Esqueleto = [Hueso; 14];
include!("../arte/huesos.rs");
const TORSO: usize = 0;
const CABEZA: usize = 1;
const GORRO: usize = 2;
const COLA: usize = 3;
const ALA_I: usize = 4;
const ALA_D: usize = 5;
const PIERNA_I: usize = 6;
const PIERNA_D: usize = 7;
const CANON: usize = 8;
const PAJA: usize = 9;
const PELO_I: usize = 10;
const PELO_D: usize = 11;
const BRAZO_I: usize = 12;
const BRAZO_D: usize = 13;

/// Punta que cuelga: hueso, cuánto la atrasa la velocidad, rigidez y freno del resorte.
const COLGANTES: [(usize, f32, f32, f32); 10] = [
    (COLA, 0.030, 95., 6.), (GORRO, 0.008, 160., 11.), (PELO_I, 0.012, 150., 9.), (PELO_D, 0.016, 150., 9.),
    (ALA_I, 0.012, 200., 12.), (ALA_D, 0.012, 200., 12.), (PIERNA_I, 0.018, 120., 7.), (PIERNA_D, 0.021, 105., 7.),
    (PAJA, 0.008, 170., 9.), (CANON, 0.004, 220., 11.),
];

// Dibujos de acción (0-5 son los ángulos)
const CALMA: usize = 6;
const PARPADEA: usize = 7;
const SALUDA: usize = 8;
const APUNTA: usize = 9;
const RETROCESO: usize = 10;
const PISTOLA: usize = 11;
const BOSTEZA: usize = 12;
const CABECEA: usize = 13;
const DUERME: usize = 14;
const SUSTO: usize = 15;
const GIRA: usize = 16;
const AGOTADA: usize = 17;

/// Ángulo desde el frente (positivo = hacia la izquierda) y dibujo. Los del lado derecho son estos reflejados.
const VISTAS: [(f32, usize); 7] = [(14., 0), (45., 1), (70., CALMA), (92., 2), (117., 3), (140., 4), (166., 5)];
const REPOSO: f32 = 70. * PI / 180.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Estado { Quieta, Vuela, Dispara, Arrastra, Carrusel, Mareada, Sueno, Dormida }
use Estado::*;

#[derive(Clone, Copy, Default)]
pub struct Entrada { pub x: f32, pub y: f32, pub izq: bool, pub der: bool, pub medio: bool, pub rueda: f32, /** Radio del puntero que se ve ahora. */ pub radio: f32 }

struct Chispa { x: f32, y: f32, vx: f32, vy: f32, vida: f32, blanca: bool }

/// Estrella disparada. Vuela en curva hasta donde esté el puntero; con edad negativa aún no ha salido.
struct Bala { origen: P, arco: f32, edad: f32 }
const VUELO: f32 = 0.3;

/// Nace en el borde del puntero, que siempre se dibuja encima, y crece según su tamaño.
struct Estallido { x: f32, y: f32, radio: f32, edad: f32 }
const DURA_ESTALLIDO: f32 = 0.45;

/// Copo que trae del portal.
struct Copo { x: f32, y: f32, fase: f32, vida: f32 }

pub struct Bruja {
    /// Centro de la ventana.
    pub x: f32,
    pub y: f32,
    pub estado: Estado,
    base: P, // posición sin el carrusel
    atlas: Pixmap,
    t: f32,
    quieto: f32,
    rumbo: f32,
    pesos: [f32; 36], // cuánto se ve cada dibujo; del 18 en adelante, reflejados
    postura: Esqueleto,
    resortes: [[P; 2]; 10], // desvío y velocidad de cada punta
    inclina: f32,
    vuelta: f32,       // fase del carrusel, 0 = en su sitio
    sentido: f32,
    impulso: f32,
    tiro: f32, // segundos desde el último disparo
    pistola: bool,
    culatazo: f32,
    racha: f32,  // 0 a 1: cuánto han sumado los disparos seguidos
    atras: f32,  // lo que ya retrocedió; sigue a la racha con suavidad
    mareo: f32,
    ultimo: P,
    clic: P,
    botones: (bool, bool),
    signo: f32,
    vueltas: Vec<f32>,
    chispas: Vec<Chispa>,
    balas: Vec<Bala>,
    estallidos: Vec<Estallido>,
    copos: Vec<Copo>,
    escena: f32, // segundos desde que empezó a entrar o a irse
    saliendo: Option<f32>, // al irse, el tamaño que tenía
    emitir: f32,
    trazo: f32, // píxeles arrastrados desde la última estrella de la estela
}

fn suave(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn mezcla(a: P, b: P, t: f32) -> P { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] }

/// Opacidad según la cercanía al borde de la ventana, para que nada se vea cortado.
fn borde(x: f32, y: f32) -> f32 { 1. - suave(CENTRO - 45., CENTRO - 12., x.abs().max(y.abs())) }

fn dif(a: f32, b: f32) -> f32 { (a - b + PI).rem_euclid(TAU) - PI }

/// Esqueleto y huesos visibles de un dibujo; del 18 en adelante, reflejado.
fn huesos(i: usize) -> (Esqueleto, u16) {
    let (e, v) = &HUESOS[i % 18];
    if i < 18 { return (*e, *v) }
    // Al reflejar, las partes izquierda y derecha se intercambian.
    let par = |j: usize| match j { 4..=7 | 10..=13 => j ^ 1, _ => j };
    let r = std::array::from_fn(|j| e[par(j)].map(|[x, y]| [-x, y]));
    (r, (0..14).fold(0, |m, j| m | (v >> par(j) & 1) << j))
}

/// Los dos dibujos vecinos de un rumbo y cuánto pesa el segundo.
fn vista(rumbo: f32) -> (usize, usize, f32) {
    let g = dif(rumbo, 0.).to_degrees();
    let nodo = |k: usize| if k < 7 { (-VISTAS[6 - k].0, VISTAS[6 - k].1 + 18) } else { VISTAS[k - 7] };
    let k = (0..14).rev().find(|&k| nodo(k).0 <= g).unwrap_or(13);
    let (a, b) = (nodo(k), nodo((k + 1) % 14));
    (a.1, b.1, (g - a.0).rem_euclid(360.) / (b.0 - a.0).rem_euclid(360.))
}

fn postura_vista((a, b, t): (usize, usize, f32)) -> Esqueleto {
    let ((a, va), (b, vb)) = (huesos(a), huesos(b));
    // Un hueso tapado solo tiene posición aproximada: manda la del dibujo donde sí se ve.
    std::array::from_fn(|j| {
        let t = match (va >> j & 1, vb >> j & 1) { (1, 0) => 0., (0, 1) => 1., _ => t };
        [mezcla(a[j][0], b[j][0], t), mezcla(a[j][1], b[j][1], t)]
    })
}

impl Bruja {
    pub fn new(x: f32, y: f32) -> Self {
        let mut pesos = [0.; 36];
        pesos[CALMA] = 1.;
        Bruja {
            x, y, estado: Quieta, base: [x, y], atlas: Pixmap::decode_png(include_bytes!("../arte/atlas.png")).unwrap(),
            t: 0., quieto: 0., rumbo: REPOSO, pesos, postura: huesos(CALMA).0, resortes: [[[0.; 2]; 2]; 10],
            inclina: 0., vuelta: 0., sentido: 1., impulso: 0., tiro: 9., pistola: false, culatazo: 0., racha: 0., atras: 0., mareo: 0.,
            ultimo: [x, y], clic: [x, y], botones: (false, false), signo: 0., vueltas: vec![], chispas: vec![], balas: vec![], estallidos: vec![], copos: vec![], escena: 0., saliendo: None, emitir: 0., trazo: 0.,
        }
    }

    /// Empieza a irse por el portal.
    pub fn irse(&mut self) {
        if self.saliendo.is_none() {
            self.saliendo = Some(self.presencia());
            self.escena = 0.;
        }
    }

    pub fn fuera(&self) -> bool { self.saliendo.is_some() && self.escena > 1. }

    pub fn en_portal(&self) -> bool { self.saliendo.is_some() || self.escena < 1.3 }

    /// Cuánto ha salido del portal: 0 dentro, 1 fuera.
    fn presencia(&self) -> f32 {
        match self.saliendo {
            Some(antes) => antes * (1. - suave(0.28, 0.68, self.escena)),
            None => suave(0.3, 0.8, self.escena),
        }
    }

    fn apertura(&self) -> f32 {
        let cierra = if self.saliendo.is_some() { 0.68 } else { 0.9 };
        suave(0., 0.3, self.escena) * (1. - suave(cierra, cierra + 0.3, self.escena))
    }

    /// Avanza `dt` segundos. Todo en píxeles lógicos (sin escala de pantalla).
    pub fn avanzar(&mut self, dt: f32, e: Entrada) {
        self.t += dt;
        self.escena += dt;
        let t = self.t;
        let (dx, dy) = (e.x - self.ultimo[0], e.y - self.ultimo[1]);
        self.ultimo = [e.x, e.y];
        let (canon, pistola) = (e.izq || e.medio, e.der);
        if dx.abs() + dy.abs() > 0.5 || canon || pistola || e.rueda != 0. { self.quieto = 0. } else { self.quieto += dt }

        // Sacudida: varios cambios de sentido horizontal en poco tiempo.
        if dx.abs() > 4. {
            if self.signo * dx < 0. { self.vueltas.push(t) }
            self.signo = dx.signum();
        }
        self.vueltas.retain(|v| t - v < 0.8);
        if self.vueltas.len() >= 6 && self.mareo <= 0. {
            self.mareo = 3.6;
            self.vueltas.clear();
        }
        self.mareo = (self.mareo - dt).max(0.);

        self.tiro += dt;
        if (canon && !self.botones.0) || (pistola && !self.botones.1) {
            self.pistola = pistola && !self.botones.1;
            // Un disparo suelto no la mueve de su sitio; los seguidos la empujan cada vez más.
            if self.tiro < 0.7 { self.racha += (1. - self.racha) * if self.pistola { 0.2 } else { 0.32 } }
            self.tiro = 0.;
            self.culatazo = if self.pistola { 4. } else { 13. };
            self.clic = [e.x, e.y];
            let arcos: &[f32] = if self.pistola { &[-60.] } else { &[-95., 95., -45.] };
            self.balas.extend(arcos.iter().enumerate().map(|(i, &arco)| Bala { origen: [0.; 2], arco, edad: -0.05 - 0.07 * i as f32 }));
        }
        self.botones = (canon, pistola);

        let antes = [self.x, self.y];
        let k = 1. - (-dt * 14.).exp();
        // En reposo la trompeta queda junto al puntero, sin taparlo.
        let meta = [e.x + 66., e.y - 6.];
        let b0 = self.base;
        self.base = mezcla(self.base, meta, k);
        let vel_base = (self.base[0] - b0[0]).hypot(self.base[1] - b0[1]) / dt;

        // Carrusel: gira mientras se mueva la rueda; al soltarla vuelve a su sitio por el camino corto.
        if e.rueda != 0. {
            self.sentido = -e.rueda.signum();
            self.impulso = 0.22; // lo justo para enlazar un paso de la rueda con el siguiente
        }
        let ocupada = self.mareo > 0. || canon || pistola || vel_base > 500.;
        if ocupada {
            self.impulso = 0.;
            // Vuelve a su sitio por el camino corto.
            self.vuelta = dif(self.vuelta, 0.) * (1. - k);
            if self.vuelta.abs() < 0.02 { self.vuelta = 0. }
        } else if self.impulso > 0. {
            self.impulso -= dt;
            self.vuelta += self.sentido * dt * 7.5;
        } else if self.vuelta != 0. {
            let d = dif(self.vuelta, 0.);
            self.sentido = -d.signum();
            self.vuelta = if d.abs() < 0.02 { 0. } else { d - (d * 9.).clamp(-9., 9.) * dt };
        }
        if self.tiro > 0.5 { self.racha *= (-dt * 3.).exp() }
        self.atras += (self.racha - self.atras) * (1. - (-dt * 16.).exp());
        let (s, c) = self.vuelta.sin_cos();
        // Más lejos, el puntero quedaría fuera de la ventana y no se verían llegar las estrellas.
        self.x = self.base[0] + 52. * (1. - c) + 40. * self.atras;
        self.y = self.base[1] + 24. * s - 30. * self.atras;
        let (vx, vy) = ((self.x - antes[0]) / dt, (self.y - antes[1]) / dt);
        let vel = vx.hypot(vy);

        let dura = if self.pistola { 0.4 } else { 0.55 };
        let arrastra = e.izq && (e.x - self.clic[0]).hypot(e.y - self.clic[1]) > 8.;
        self.estado = if self.mareo > 0. {
            Mareada
        } else if arrastra {
            Arrastra
        } else if self.tiro < dura || canon || pistola {
            Dispara
        } else if self.impulso > 0. || self.vuelta.abs() > 0.3 {
            Carrusel
        } else if vel_base > 40. {
            Vuela
        } else if self.quieto > 11. {
            Dormida
        } else if self.quieto > 8. {
            Sueno
        } else {
            Quieta
        };

        // Hacia dónde mira. En el carrusel el círculo está acostado, por eso manda la fase y no la velocidad.
        let meta = match self.estado {
            Carrusel => if self.sentido > 0. { -self.vuelta } else { PI - self.vuelta },
            Vuela => (-vx).atan2(vy),
            Arrastra if vel > 60. => (-vx).atan2(vy),
            _ => REPOSO,
        };
        let mut d = dif(meta, self.rumbo);
        // Media vuelta justa: siempre pasando por el frente, para que se le vea la cara.
        if d.abs() > 2.7 && d * dif(self.rumbo, 0.) > 0. { d -= TAU * d.signum() }
        let giro = match self.estado { Vuela | Arrastra => 9., Quieta | Sueno | Dormida => 7., _ => 22. };
        self.rumbo = dif(self.rumbo + d * (1. - (-dt * giro).exp()), 0.);

        let f = self.tiro / dura;
        let accion = match self.estado {
            Vuela | Carrusel => None,
            Mareada if self.mareo > 3.1 => Some(SUSTO),
            Mareada if self.mareo > 1.3 => Some(GIRA),
            Mareada => Some(AGOTADA),
            Dispara if self.pistola && (f < 1. || pistola) => Some(PISTOLA),
            Dispara if f < 0.35 => Some(RETROCESO),
            Dispara | Arrastra => Some(APUNTA),
            Sueno if self.quieto < 9.6 => Some(BOSTEZA),
            Sueno => Some(CABECEA),
            Dormida => Some(DUERME),
            Quieta if (3.5..5.3).contains(&self.quieto) => Some(SALUDA),
            Quieta if t % 4. > 3.86 => Some(PARPADEA),
            Quieta => Some(CALMA),
        };
        // Las acciones están dibujadas en el ángulo de reposo: antes hay que terminar de girar.
        let accion = accion.filter(|_| dif(self.rumbo, REPOSO).abs() < if self.estado == Arrastra { 0.6 } else { 0.35 });
        let mut metas = [0.; 36];
        let meta = if let Some(a) = accion {
            metas[a] = 1.;
            huesos(a).0
        } else {
            let (a, b, t) = vista(self.rumbo);
            // Los huesos se mueven todo el tramo; el dibujo cambia de golpe, con un fundido muy corto.
            // Solo cambia al pasar bien de la mitad: así no se queda a medias entre dos.
            let a_antes = self.pesos[a] > self.pesos[b];
            let segundo = t > if a_antes { 0.6 } else { 0.4 };
            metas[if segundo { b } else { a }] = 1.;
            // Cada dibujo se estira solo parte del camino; si llega hasta el otro ángulo, la escoba se parte.
            postura_vista((a, b, if segundo { 1. - (1. - t) * 0.6 } else { t * 0.6 }))
        };
        let ritmo = match self.estado { Dispara => 45., Sueno | Dormida => 6., Quieta | Mareada => 16., _ => 30. };
        let k = 1. - (-dt * ritmo).exp();
        for (p, m) in self.pesos.iter_mut().zip(metas) {
            *p += (m - *p) * k;
            if *p < 0.02 && m == 0. { *p = 0. }
        }
        for (p, m) in self.postura.iter_mut().flatten().zip(meta.iter().flatten()) { *p = mezcla(*p, *m, k) }

        // Puntas sueltas: la velocidad las atrasa y un resorte las hace rebotar.
        for (r, &(_, lastre, rigidez, freno)) in self.resortes.iter_mut().zip(&COLGANTES) {
            for (eje, v) in [vx, vy].into_iter().enumerate() {
                let meta = -v.clamp(-900., 900.) * lastre;
                r[1][eje] += ((meta - r[0][eje]) * rigidez - r[1][eje] * freno) * dt;
                r[0][eje] += r[1][eje] * dt;
            }
        }
        if self.tiro == 0. && !self.pistola {
            self.resortes[0][1][0] += 260.;
            self.resortes[6][1][0] -= 160.;
            self.resortes[7][1][0] -= 160.;
        }

        let meta = match self.estado {
            Vuela | Carrusel => (-vy / 1500.).clamp(-0.28, 0.28) * self.rumbo.sin(),
            Arrastra => -0.1 * self.rumbo.sin() + (t * 38.).sin() * 0.02,
            Mareada if self.mareo > 1.3 && self.mareo < 3.1 => (t * 6.).sin() * 0.16,
            _ => 0.,
        };
        self.inclina += (meta - self.inclina) * (1. - (-dt * 12.).exp());
        self.culatazo *= (-dt * 9.).exp();

        self.emitir = if vel > 120. { self.emitir + dt * 45. } else { 0. };
        while self.emitir >= 1. {
            self.emitir -= 1.;
            let r = (t * 7919. + self.emitir * 131.).sin();
            let [u, v] = self.a_pantalla(self.postura[PAJA][1]);
            // Heredan parte de la velocidad para no quedar fuera de la ventana al instante.
            self.chispas.push(Chispa { x: self.x + u, y: self.y + v + r * 7., vx: vx * 0.5, vy: vy * 0.5 + r * 25., vida: 1., blanca: r > 0. });
        }
        // Al seleccionar o arrastrar, el puntero deja estrellas repartidas por su camino.
        if arrastra {
            const CADA: f32 = 11.;
            let largo = dx.hypot(dy);
            self.trazo += largo;
            while self.trazo >= CADA {
                self.trazo -= CADA;
                let f = (self.trazo / largo).min(1.);
                let r = (t * 5231. + self.trazo * 97.).sin();
                self.chispas.push(Chispa { x: e.x - dx * f, y: e.y - dy * f + r * 5., vx: r * 12., vy: -14., vida: 1.15 + r * 0.25, blanca: r > 0.4 });
            }
        }
        for c in &mut self.chispas {
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            c.vy += 60. * dt;
            c.vida -= dt * 1.7;
        }
        self.chispas.retain(|c| c.vida > 0.);

        if self.saliendo.is_none() && (0.35..2.4).contains(&self.escena) && self.copos.len() < 45 {
            let azar = |k: f32| ((t * k).sin() * 9973.).rem_euclid(2.) - 1.;
            self.copos.push(Copo { x: self.x + 4. + azar(977.) * 62., y: self.y - 18. + azar(613.) * 42., fase: azar(389.) * PI, vida: 1. });
        }
        for c in &mut self.copos {
            c.x += (t * 3. + c.fase).sin() * 22. * dt;
            c.y += 38. * dt;
            c.vida -= dt * 0.7;
        }
        self.copos.retain(|c| c.vida > 0.);
        for b in &mut self.estallidos { b.edad += dt }
        self.estallidos.retain(|b| b.edad < DURA_ESTALLIDO);
        let [u, v] = self.boca();
        for b in &mut self.balas {
            if b.edad <= 0. { b.origen = [self.x + u, self.y + v] }
            b.edad += dt;
            if b.edad >= VUELO { self.estallidos.push(Estallido { x: e.x, y: e.y, radio: e.radio, edad: 0. }) }
        }
        self.balas.retain(|b| b.edad < VUELO);
    }

    /// De dónde sale el disparo, respecto al centro de la ventana.
    fn boca(&self) -> P {
        let q = self.pose();
        let m = q[BRAZO_I][1];
        self.a_pantalla(if self.pistola { [m[0] - 42., m[1] - 17.] } else { q[CANON][1] })
    }

    /// Postura del instante: la base más resortes, respiración, aleteo y gestos.
    fn pose(&self) -> Esqueleto {
        let mut q = self.postura;
        let t = self.t;
        for (r, &(h, ..)) in self.resortes.iter().zip(&COLGANTES) {
            q[h][1][0] += r[0][0];
            q[h][1][1] += r[0][1];
        }
        let volando = matches!(self.estado, Vuela | Carrusel | Arrastra);
        let aleteo = match self.estado {
            Dormida => (t * 1.9).sin() * 1.5,
            Mareada if self.mareo < 1.3 => 0.,
            _ if volando => (t * 24.).sin() * 13.,
            _ => (t * 5.).sin() * 6.,
        };
        q[ALA_I][1][1] += aleteo;
        q[ALA_D][1][1] += aleteo;
        q[COLA][1][0] += (t * 2.1).sin() * 2.5;
        q[PIERNA_I][1][0] += (t * 1.9).sin() * 3.5;
        q[PIERNA_D][1][0] += (t * 1.9 + 2.2).sin() * 3.5;

        // Mueve la cabeza entera: cara, gorro y pelo.
        let mut cabeza = |x: f32, y: f32| {
            for (h, f) in [(CABEZA, 0.5), (GORRO, 1.), (COLA, 1.), (PELO_I, 0.8), (PELO_D, 0.8)] {
                for (i, p) in q[h].iter_mut().enumerate() {
                    // La barbilla casi no se mueve: la cabeza gira desde el cuello.
                    let f = if h == CABEZA && i == 0 { 0.2 } else if h == CABEZA { 0.9 } else { f };
                    p[0] += x * f;
                    p[1] += y * f;
                }
            }
        };
        match self.estado {
            Dormida => cabeza(0., (t * 1.9).sin() * 2.5),
            Sueno if self.quieto > 9.6 => cabeza(-3. * (t * 3.).sin().max(0.), 7. * (t * 3.).sin().max(0.)),
            Mareada if self.mareo > 3.1 => cabeza((t * 60.).sin() * 1.5, 0.),
            Mareada if self.mareo > 1.3 => cabeza((t * 7.).sin() * 9., (t * 14.).sin() * 2.),
            Arrastra => cabeza((t * 38.).sin(), 0.),
            _ => cabeza(0., (t * 2.4).sin() * 1.3),
        }
        if self.pesos[SALUDA] > 0.5 { q[BRAZO_D][1][0] += (t * 13.).sin() * 9. }
        if self.pesos[GIRA] > 0.5 {
            q[BRAZO_I][1][1] += (t * 9.).sin() * 9.;
            q[BRAZO_D][1][1] -= (t * 9.).sin() * 9.;
        }
        if self.pistola && self.pesos[PISTOLA] > 0.3 {
            let golpe = (-self.tiro * 13.).exp();
            q[BRAZO_I][1][0] += 9. * golpe;
            q[BRAZO_I][1][1] -= 20. * golpe;
        }
        if self.estado == Dormida { q[TORSO][0][1] += (t * 1.9).sin() * 2. }
        q
    }

    fn flota(&self) -> f32 { (self.t * 2.4).sin() * 2.5 }

    /// Se ve más chica cuando pasa por detrás en el carrusel o retrocede disparando.
    fn tam(&self) -> f32 { TAM * (1. + 0.13 * self.vuelta.sin() - 0.25 * self.atras) * self.presencia().max(0.01) }

    /// De coordenadas del dibujo (desde el eje) a píxeles lógicos desde el centro de la ventana.
    fn a_pantalla(&self, [u, v]: P) -> P {
        let (s, c) = self.inclina.sin_cos();
        let (u, v) = (u * self.tam() + self.culatazo, v * self.tam());
        [u * c - v * s, u * s + v * c + self.flota()]
    }

    /// Color premultiplicado en (u, v) del dibujo, con interpolación bilineal.
    fn muestra(&self, i: usize, u: f32, v: f32) -> [f32; 4] {
        let max = (CUADRO - 1) as f32;
        if !(u >= 0. && v >= 0. && u < max && v < max) { return [0.; 4] }
        let (x, y) = (u as usize, v as usize); // sin floor(): es una llamada lenta y esto corre por cada píxel
        let (fx, fy) = (u - x as f32, v - y as f32);
        let ancho = CUADRO * 6 * 4;
        let i = (y + i / 6 * CUADRO) * ancho + (x + i % 6 * CUADRO) * 4;
        let (a, b) = (&self.atlas.data()[i..i + 8], &self.atlas.data()[i + ancho..i + ancho + 8]);
        if a[3] | a[7] | b[3] | b[7] == 0 { return [0.; 4] }
        std::array::from_fn(|k| {
            let arriba = a[k] as f32 * (1. - fx) + a[k + 4] as f32 * fx;
            let abajo = b[k] as f32 * (1. - fx) + b[k + 4] as f32 * fx;
            arriba * (1. - fy) + abajo * fy
        })
    }

    fn cuerpo(&self, pm: &mut Pixmap, escala: f32) {
        // La deformación se calcula en una malla y se interpola: es suave y cuesta mucho menos.
        const PASO: f32 = 12.;
        const N: usize = 27;
        const ORIGEN: f32 = -(N as f32 - 1.) * PASO / 2.;
        let q = self.pose();
        // Al cubo, domina un solo dibujo y casi no se ven dos superpuestos.
        let cubo = self.pesos.map(|p| p * p * p);
        let total: f32 = cubo.iter().filter(|p| **p > 0.004).sum();
        let capas: Vec<(usize, f32, Vec<P>)> = cubo.iter().enumerate().filter(|(_, p)| **p > 0.004).map(|(i, p)| {
            let malla = malla(&q, i, N, ORIGEN, PASO);
            (i, p / total, malla)
        }).collect();

        let (s, c) = self.inclina.sin_cos();
        let (tam, flota) = (self.tam(), self.flota());
        let lado = pm.width() as i32;
        let (a, b) = (((CENTRO - 92.) * escala) as i32, ((CENTRO + 92.) * escala) as i32);
        let datos = pm.data_mut();
        for py in a.max(0)..b.min(lado) {
            for px in a.max(0)..b.min(lado) {
                // Camino inverso de `a_pantalla`.
                let x = (px as f32 + 0.5) / escala - CENTRO;
                let y = (py as f32 + 0.5) / escala - CENTRO - flota;
                let gx = ((x * c + y * s - self.culatazo) / tam - ORIGEN) / PASO;
                let gy = ((y * c - x * s) / tam - ORIGEN) / PASO;
                if gx < 0. || gy < 0. || gx >= (N - 1) as f32 || gy >= (N - 1) as f32 { continue }
                let (ix, iy) = (gx as usize, gy as usize);
                let (fx, fy) = (gx - ix as f32, gy - iy as f32);
                let mut color = [0.; 4];
                for (i, peso, malla) in &capas {
                    let m = iy * N + ix;
                    let [u, v] = mezcla(mezcla(malla[m], malla[m + 1], fx), mezcla(malla[m + N], malla[m + N + 1], fx), fy);
                    let u = if *i < 18 { u } else { -u };
                    let r = self.muestra(i % 18, u + EJE.0 - 0.5, v + EJE.1 - 0.5);
                    for (c, r) in color.iter_mut().zip(r) { *c += r * peso }
                }
                if color[3] == 0. { continue }
                let i = ((py * lado + px) * 4) as usize;
                let resto = 1. - color[3] / 255.;
                for (d, c) in datos[i..i + 4].iter_mut().zip(color) { *d = (c + *d as f32 * resto + 0.5).min(255.) as u8 }
            }
        }
    }

    /// Montoncito bajo ella: crece al llegar y se derrite en un charco que se seca.
    fn nieve(&self, pm: &mut Pixmap, tr: Transform) {
        let e = self.escena;
        if self.saliendo.is_some() || e > 5.2 { return }
        let (crece, funde) = (suave(0.45, 1.1, e), suave(2., 4.2, e));
        let charco = funde * (1. - suave(4.2, 5.2, e));
        ovalo(pm, 0., 67., 34. + 10. * funde, 5., (120, 185, 235), charco * 0.6, tr);
        ovalo(pm, -9., 65.5, 11., 1.3, (255, 255, 255), charco * 0.7, tr);
        let alto = crece * (1. - funde);
        for (tinta, baja) in [((150, 190, 225), 1.5), ((250, 253, 255), 0.)] {
            for (x, r, h) in [(-21., 15., 7.), (20., 17., 8.), (0., 25., 12.)] {
                ovalo(pm, x * crece, 68. - h * 0.5 * alto + baja, r * crece * (1. - 0.35 * funde), h * alto, tinta, 1., tr);
            }
        }
    }

    /// Corona navideña con un remolino de noche dentro.
    fn portal(&self, pm: &mut Pixmap, tr: Transform) {
        let a = self.apertura();
        if a < 0.02 { return }
        let (t, r) = (self.t, 60. * a);
        circulo(pm, 0., 0., r, (22, 34, 92), 1., tr);
        circulo(pm, 0., 0., r * 0.72, (44, 74, 160), 1., tr);
        circulo(pm, 0., 0., r * 0.4, (120, 175, 240), 1., tr);
        // Tres brazos de luz que giran hacia el centro.
        for k in 0..36 {
            let f = (k / 3) as f32 / 12.;
            let (s, c) = ((k % 3) as f32 * TAU / 3. + f * 3.6 + t * 5.).sin_cos();
            circulo(pm, c * r * f * 0.92, s * r * f * 0.92, (1.2 + 3.2 * (1. - f)) * a, (225, 240, 255), 0.85, tr);
        }
        for k in 0..26 {
            let (s, c) = (k as f32 * TAU / 26. + t * 0.6).sin_cos();
            let d = r * if k % 2 == 0 { 1.03 } else { 0.95 };
            estrella(pm, c * d, s * d, 13.5 * a, 7, if k % 2 == 0 { (20, 92, 48) } else { (38, 140, 70) }, 1., tr);
        }
        for k in 0..13 {
            let (s, c) = (k as f32 * TAU / 13. + t * 0.6).sin_cos();
            let brilla = (t * 9. + k as f32 * 2.1).sin() > 0.;
            let tinta = [(225, 40, 45), (255, 205, 70), (120, 200, 255)][k % 3];
            if brilla { circulo(pm, c * r, s * r, 6.5 * a, tinta, 0.35, tr) }
            circulo(pm, c * r, s * r, 3.8 * a, tinta, 1., tr);
            circulo(pm, c * r - 1.2 * a, s * r - 1.2 * a, 1.2 * a, (255, 255, 255), 0.9, tr);
        }
        // El lazo se queda arriba aunque la corona gire.
        for lado in [-1., 1.] {
            ovalo(pm, lado * 11. * a, -r, 10. * a, 6.5 * a, (150, 18, 28), 1., tr);
            ovalo(pm, lado * 11. * a, -r, 7.5 * a, 4.5 * a, (225, 40, 45), 1., tr);
        }
        circulo(pm, 0., -r, 5. * a, (255, 205, 70), 1., tr);
    }

    pub fn dibujar(&self, pm: &mut Pixmap, escala: f32) {
        pm.fill(Color::TRANSPARENT);
        let tr = Transform::from_scale(escala, escala);
        let oro = (255, 205, 70);

        self.nieve(pm, tr);
        self.portal(pm, tr);

        // La sombra no flota: así se nota que ella sí.
        let r = (26. - self.flota()) * self.tam() / TAM;
        let sombra = PathBuilder::from_oval(Rect::from_xywh(CENTRO - r, CENTRO + 62., r * 2., 9.).unwrap()).unwrap();
        pm.fill_path(&sombra, &color((0, 0, 0), 45), FillRule::Winding, tr, None);

        for c in &self.chispas {
            let (x, y) = (c.x - self.x, c.y - self.y);
            // Se apagan antes del borde de la ventana.
            let alfa = c.vida.min(1.) * borde(x, y);
            if alfa > 0. { estrella(pm, x, y, 1.5 + 4. * c.vida, 4, if c.blanca { (255, 255, 255) } else { oro }, alfa, tr) }
        }

        for b in &self.estallidos {
            let (x, y, f) = (b.x - self.x, b.y - self.y, b.edad / DURA_ESTALLIDO);
            let lejos = 1. - (1. - f) * (1. - f);
            let alfa = (1. - f * f) * borde(x, y);
            if alfa <= 0. { continue }
            if f < 0.4 {
                let (r, a) = (b.radio * 2.1 * (1. - (f / 0.4).powi(2)), borde(x, y)); // se encoge: transparente se veía gris
                estrella(pm, x, y, r, 8, (255, 140, 30), a, tr);
                estrella(pm, x, y, r * 0.75, 8, (255, 245, 170), a, tr);
            }
            for i in 0..10 {
                let (s, c) = (i as f32 * TAU / 10. + b.x + f).sin_cos();
                // Unas llegan más lejos que otras.
                let d = b.radio + (b.radio * 1.2 + 8.) * lejos * if i % 2 == 0 { 1. } else { 0.55 };
                let r = (b.radio * 0.25 + 3.5) * (1. - 0.6 * f);
                let (px, py) = (x + c * d, y + s * d);
                let a = alfa * borde(px, py);
                if i % 2 == 0 {
                    estrella(pm, px, py, r + 1.5, 5, (150, 80, 10), a, tr);
                    estrella(pm, px, py, r, 5, (255, 225, 90), a, tr);
                } else {
                    estrella(pm, px, py, r, 4, (255, 255, 255), a, tr);
                }
            }
        }

        for c in &self.copos {
            let (x, y) = (c.x - self.x, c.y - self.y);
            let (r, a) = (1.5 + 3.5 * c.vida.sqrt(), (c.vida * 3.).min(1.) * borde(x, y));
            estrella(pm, x, y, r + 1.2, 6, (95, 150, 205), a * 0.7, tr);
            estrella(pm, x, y, r, 6, (255, 255, 255), a, tr);
        }

        if self.presencia() > 0.04 { self.cuerpo(pm, escala) }

        let destello = if self.pistola { 0.08 } else { 0.12 };
        // Con el dibujo de disparo ya a la vista, si no el fogonazo sale de la nada.
        if self.tiro < destello && self.pesos[PISTOLA] + self.pesos[RETROCESO] > 0.4 {
            let r = if self.pistola { 12. } else { 21. };
            let [x, y] = self.boca();
            let f = 1. - self.tiro / destello * 0.5;
            estrella(pm, x, y, r * f, 8, (255, 140, 30), 1., tr);
            estrella(pm, x, y, r * f * 0.65, 8, (255, 245, 170), 1., tr);
        }
        for b in self.balas.iter().filter(|b| b.edad > 0.) {
            // De la cola a la cabeza, para que la estrella quede encima de su estela.
            for k in (0..5).rev() {
                let f = b.edad / VUELO - k as f32 * 0.07;
                if f < 0. { continue }
                let control = [(b.origen[0] + self.ultimo[0]) / 2., (b.origen[1] + self.ultimo[1]) / 2. + b.arco];
                let [x, y] = mezcla(mezcla(b.origen, control, f), mezcla(control, self.ultimo, f), f);
                let (x, y) = (x - self.x, y - self.y);
                let alfa = (1. - k as f32 * 0.2) * borde(x, y);
                if alfa <= 0. { continue }
                let r = 8.5 - k as f32 * 1.4;
                if k == 0 { estrella(pm, x, y, r + 2.5, 5, (150, 80, 10), alfa, tr) }
                estrella(pm, x, y, r, 5, if k == 0 { (255, 225, 90) } else { oro }, alfa, tr);
            }
        }
        let [gx, gy] = self.a_pantalla(self.postura[GORRO][0]);
        if self.estado == Mareada {
            for i in 0..3 {
                let a = self.t * 5. + i as f32 * TAU / 3.;
                estrella(pm, gx + a.cos() * 28., gy - 12. + a.sin() * 7., 6., 5, oro, 1., tr);
            }
        }
        if self.estado == Dormida {
            for i in 0..2 {
                let f = (self.t * 0.4 + i as f32 * 0.5).fract();
                let (x, y, g) = (CENTRO + gx - 6. - f * 10., CENTRO + gy - 26. - f * 28., 2.5 + f * 3.);
                let mut b = PathBuilder::new();
                b.move_to(x - g, y - g);
                b.line_to(x + g, y - g);
                b.line_to(x - g, y + g);
                b.line_to(x + g, y + g);
                let z = b.finish().unwrap();
                let alfa = ((1. - f) * 255.) as u8;
                for (width, tinta) in [(4.5, (255, 255, 255)), (1.8, (60, 40, 90))] {
                    let t = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                    pm.stroke_path(&z, &color(tinta, alfa), &t, tr, None);
                }
            }
        }
    }
}

/// Para cada nodo de la malla, de qué punto del dibujo `i` sale el color cuando sus huesos se llevan a `q`.
fn malla(q: &Esqueleto, i: usize, n: usize, origen: f32, paso: f32) -> Vec<P> {
    let (o, visibles) = huesos(i);
    let resta = |a: P, b: P| [a[0] - b[0], a[1] - b[1]];
    let datos: Vec<_> = (0..14).filter(|j| visibles >> j & 1 == 1).map(|j| {
        let (d, g) = (resta(q[j][1], q[j][0]), resta(o[j][1], o[j][0]));
        let (ld, lg) = ((d[0] * d[0] + d[1] * d[1]).max(16.), g[0].hypot(g[1]).max(4.));
        (q[j][0], d, ld, o[j][0], g, [-g[1] / lg, g[0] / lg])
    }).collect();
    (0..n * n).map(|k| {
        let x = [origen + (k % n) as f32 * paso, origen + (k / n) as f32 * paso];
        let (mut suma, mut total) = ([0.; 2], 0.);
        for &(p, d, ld, op, g, perp) in &datos {
            let r = resta(x, p);
            let u = (r[0] * d[0] + r[1] * d[1]) / ld;
            let v = (r[1] * d[0] - r[0] * d[1]) / ld.sqrt();
            let c = u.clamp(0., 1.);
            // Fuera del hueso no se estira: solo se traslada con su extremo más cercano.
            let extra = (u - c) * ld.sqrt() / (g[0].hypot(g[1])).max(4.);
            let dist = (r[0] - d[0] * c).hypot(r[1] - d[1] * c);
            let peso = 1. / (5. + dist);
            let peso = peso * peso * peso;
            suma[0] += (op[0] + g[0] * (c + extra) + perp[0] * v) * peso;
            suma[1] += (op[1] + g[1] * (c + extra) + perp[1] * v) * peso;
            total += peso;
        }
        [suma[0] / total, suma[1] / total]
    }).collect()
}

fn color((r, g, b): (u8, u8, u8), a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p
}

#[allow(clippy::too_many_arguments)]
fn ovalo(pm: &mut Pixmap, x: f32, y: f32, rx: f32, ry: f32, tinta: (u8, u8, u8), alfa: f32, tr: Transform) {
    if rx < 0.3 || ry < 0.3 || alfa <= 0. { return }
    let p = Rect::from_xywh(CENTRO + x - rx, CENTRO + y - ry, rx * 2., ry * 2.).and_then(PathBuilder::from_oval);
    if let Some(p) = p { pm.fill_path(&p, &color(tinta, (alfa * 255.) as u8), FillRule::Winding, tr, None) }
}

fn circulo(pm: &mut Pixmap, x: f32, y: f32, r: f32, tinta: (u8, u8, u8), alfa: f32, tr: Transform) { ovalo(pm, x, y, r, r, tinta, alfa, tr) }

#[allow(clippy::too_many_arguments)]
fn estrella(pm: &mut Pixmap, x: f32, y: f32, radio: f32, puntas: usize, tinta: (u8, u8, u8), alfa: f32, tr: Transform) {
    let mut b = PathBuilder::new();
    for i in 0..puntas * 2 {
        let a = i as f32 * PI / puntas as f32 - PI / 2.;
        let r = if i % 2 == 0 { radio } else { radio * 0.42 };
        let q = (CENTRO + x + a.cos() * r, CENTRO + y + a.sin() * r);
        if i == 0 { b.move_to(q.0, q.1) } else { b.line_to(q.0, q.1) }
    }
    b.close();
    if let Some(c) = b.finish() { pm.fill_path(&c, &color(tinta, (alfa * 255.) as u8), FillRule::Winding, tr, None) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const Q: Entrada = Entrada { x: 0., y: 0., izq: false, der: false, medio: false, rueda: 0., radio: 20. };
    const L: u32 = LADO as u32;

    fn correr(g: &mut Bruja, seg: f32, mut f: impl FnMut(f32) -> Entrada) {
        for i in 0..(seg * 60.).round() as usize { g.avanzar(1. / 60., f(i as f32 / 60.)) }
    }

    fn nueva() -> Bruja {
        let mut g = Bruja::new(0., 0.);
        g.escena = 9.; // ya llegó
        correr(&mut g, 1., |_| Q);
        g
    }

    #[test]
    fn estados() {
        let mut g = nueva();
        assert_eq!(g.estado, Quieta);
        correr(&mut g, 8., |_| Q);
        assert_eq!(g.estado, Sueno);
        correr(&mut g, 3., |_| Q);
        assert_eq!(g.estado, Dormida);
        // Un clic breve la despierta y el disparo se ve completo.
        g.avanzar(1. / 60., Entrada { izq: true, ..Q });
        correr(&mut g, 0.1, |_| Q);
        assert!(g.estado == Dispara && !g.pistola && g.pesos[RETROCESO] > 0.9);
        correr(&mut g, 0.6, |_| Q);
        assert_eq!(g.estado, Quieta);
        g.avanzar(1. / 60., Entrada { der: true, ..Q });
        assert!(g.estado == Dispara && g.pistola);
        correr(&mut g, 0.5, |t| Entrada { izq: true, x: t * 200., ..Q });
        assert_eq!(g.estado, Arrastra);
        correr(&mut g, 0.6, |t| Entrada { x: 100. + t * 900., ..Q });
        assert!(g.estado == Vuela && (g.rumbo + PI / 2.).abs() < 0.2, "mira a la derecha: {}", g.rumbo);
        correr(&mut g, 2., |t| Entrada { x: (t * 30.).sin() * 100., ..Q });
        assert_eq!(g.estado, Mareada);
        correr(&mut g, 5., |_| Q);
        assert!(g.estado == Quieta && g.chispas.is_empty());
        assert!(g.pesos[CALMA] + g.pesos[PARPADEA] + g.pesos[SALUDA] > 0.99);
    }

    /// Aunque se haga clic muy rápido, cada estrella llega al puntero y estalla ahí.
    #[test]
    fn estrellas_llegan() {
        let mut g = nueva();
        for _ in 0..3 {
            g.avanzar(1. / 60., Entrada { izq: true, ..Q });
            correr(&mut g, 0.05, |_| Q);
        }
        assert_eq!(g.balas.len(), 9);
        let mut estallidos = 0;
        for _ in 0..60 {
            let antes = g.balas.len();
            g.avanzar(1. / 60., Entrada { x: 40., y: 10., ..Q });
            estallidos += antes - g.balas.len();
            if antes > g.balas.len() {
                let c = g.estallidos.last().unwrap();
                assert!(c.x == 40. && c.y == 10. && c.radio == 20.);
            }
        }
        assert_eq!(estallidos, 9);
    }

    /// La estela sale al arrastrar con el botón pulsado, no al mover el puntero sin más.
    #[test]
    fn estela_al_seleccionar() {
        for izq in [true, false] {
            let mut g = nueva();
            correr(&mut g, 1.2, |_| Entrada { izq, ..Q });
            assert!(g.chispas.is_empty());
            correr(&mut g, 0.8, |t| Entrada { izq, x: t * 90., ..Q });
            assert_eq!(g.chispas.len() >= 3, izq, "{}", g.chispas.len());
            assert!(g.chispas.iter().all(|c| c.x > -5. && c.x < 80. && c.y.abs() < 25.));
        }
    }

    /// Un disparo no la mueve; una ráfaga la aleja cada vez más, con tope, y luego vuelve.
    #[test]
    fn retroceso_se_acumula() {
        let mut g = nueva();
        let x0 = g.x;
        let mut lejos = vec![];
        for _ in 0..12 {
            g.avanzar(1. / 60., Entrada { izq: true, ..Q });
            correr(&mut g, 0.2, |_| Q);
            lejos.push(g.x - x0);
        }
        assert!(lejos[0].abs() < 1. && lejos[1] > 8. && lejos[3] > lejos[1] + 8., "{lejos:?}");
        assert!(lejos.iter().all(|&d| d <= 41.) && g.tam() < TAM * 0.8);
        correr(&mut g, 3., |_| Q);
        assert!((g.x - x0).abs() < 1. && g.estado == Quieta);
    }

    #[test]
    fn carrusel() {
        for rueda in [1., -1.] {
            let mut g = nueva();
            let x0 = g.x;
            let mut lejos = 0f32;
            for i in 0..72 {
                g.avanzar(1. / 60., Entrada { rueda: if i % 9 == 0 { rueda } else { 0. }, ..Q });
                lejos = lejos.max(g.x - x0);
            }
            assert!(lejos > 95. && g.vuelta.abs() > TAU, "con la rueda en marcha da vueltas enteras: {lejos} {}", g.vuelta);
            correr(&mut g, 0.9, |_| Q);
            assert!((g.x - x0).abs() < 2. && g.estado == Quieta, "al soltarla para: {}", g.x - x0);
        }
    }

    #[test]
    fn portal() {
        let mut g = Bruja::new(0., 0.);
        assert!(g.presencia() == 0.);
        correr(&mut g, 1.5, |_| Q);
        assert!(g.presencia() == 1. && g.apertura() == 0. && !g.copos.is_empty());
        correr(&mut g, 4., |_| Q);
        assert!(g.copos.is_empty() && !g.fuera());
        g.irse();
        correr(&mut g, 1.1, |_| Q);
        let mut pm = Pixmap::new(L, L).unwrap();
        g.dibujar(&mut pm, 1.);
        assert!(g.fuera() && pm.pixels().iter().all(|p| p.alpha() < 60), "no queda nada a la vista");
    }

    #[test]
    fn carrusel_se_invierte() {
        for rueda in [1., -1.] {
            let mut g = nueva();
            let x0 = g.x;
            for _ in 0..3 { g.avanzar(1. / 60., Entrada { rueda, ..Q }) }
            correr(&mut g, 0.15, |_| Q);
            let (fase, x) = (g.vuelta, g.x);
            g.avanzar(1. / 60., Entrada { rueda: -rueda, ..Q });
            assert!((g.vuelta - fase) * fase < 0. && (g.x - x).abs() < 12., "cambia ya y sin saltar");
            correr(&mut g, 0.15, |_| Q);
            let meta = if g.sentido > 0. { -g.vuelta } else { PI - g.vuelta };
            assert!(dif(g.rumbo, meta).abs() < 0.6, "mira hacia donde va: {} {meta}", g.rumbo);
            correr(&mut g, 4., |_| Q);
            assert!(g.vuelta == 0. && (g.x - x0).abs() < 1. && g.estado == Quieta);
        }
    }

    /// Al cambiar de lado pasa por el frente y nunca se aplasta.
    #[test]
    fn giro_con_volumen() {
        let mut g = nueva();
        correr(&mut g, 0.6, |t| Entrada { x: -900. * t, ..Q });
        let mut frente = false;
        for i in 0..40 {
            g.avanzar(1. / 60., Entrada { x: -540. + 15. * i as f32, ..Q });
            frente |= g.rumbo.abs() < 0.35;
            let mut pm = Pixmap::new(L, L).unwrap();
            g.cuerpo(&mut pm, 1.);
            let area = pm.pixels().iter().filter(|p| p.alpha() > 128).count();
            assert!((2600..6500).contains(&area), "cuadro {i}: {area}");
        }
        assert!(frente);
    }

    /// Nada se corta contra el borde. Con HOJA=carpeta guarda una tira por animación.
    #[test]
    fn dibujo_cabe() {
        type F = fn(f32) -> Entrada;
        let sacude: F = |t| Entrada { x: if t < 0.6 { (t * 40.).sin() * 100. } else { 0. }, ..Q };
        let tiras: [(&str, f32, f32, F); 17] = [
            ("giro", 0.5, 0.05, |t| Entrada { x: if t < 0.55 { -900. * t } else { -495. + 900. * (t - 0.55) }, ..Q }),
            ("sube", 0., 0.06, |t| Entrada { x: 500. * t, y: -900. * t, ..Q }),
            ("carrusel", 0., 0.09, |t| Entrada { rueda: if t < 0.6 { -1. } else { 0. }, ..Q }),
            ("invierte", 0., 0.05, |t| Entrada { rueda: if t < 0.04 { -1. } else if (0.25..0.29).contains(&t) { 1. } else { 0. }, ..Q }),
            ("canon", 0., 0.05, |t| Entrada { izq: t < 0.05, ..Q }),
            ("enlace", 0.3, 0.05, |t| Entrada { der: t < 0.05, radio: 24., ..Q }),
            ("texto", 0.3, 0.05, |t| Entrada { der: t < 0.05, radio: 12., ..Q }),
            ("entra1", 0.1, 0.1, |_| Q),
            ("entra2", 1.3, 0.35, |_| Q),
            ("sale", 0.05, 0.08, |_| Q),
            ("rafaga", 0., 0.17, |t| Entrada { izq: t < 1.2 && t % 0.2 < 0.05, ..Q }),
            ("pistola", 0., 0.04, |t| Entrada { der: t < 0.05, ..Q }),
            ("arrastra", 0.2, 0.05, |t| Entrada { izq: true, x: t * -300., ..Q }),
            ("selecciona", 0.6, 0.06, |t| Entrada { izq: true, x: (t - 0.6).max(0.) * 450., ..Q }),
            ("mareo", 0.35, 0.28, sacude),
            ("sueno", 6.9, 0.45, |_| Q),
            ("calma", 2., 0.16, |_| Q),
        ];
        for (nombre, desde, cada, f) in tiras {
            let mut g = if nombre.starts_with("entra") { Bruja::new(0., 0.) } else { nueva() };
            if nombre == "sale" { g.irse() }
            correr(&mut g, desde, f);
            let mut tira = Pixmap::new(210 * 6, 210 * 2).unwrap();
            tira.fill(Color::from_rgba8(150, 175, 190, 255));
            let mut t = desde;
            for i in 0..12 {
                let mut pm = Pixmap::new(L, L).unwrap();
                g.dibujar(&mut pm, 1.);
                let borde = |i: u32| [(i, 0), (i, L - 1), (0, i), (L - 1, i)];
                assert!((0..L).flat_map(borde).all(|(x, y)| pm.pixel(x, y).unwrap().alpha() == 0), "{nombre} {i} se corta");
                let medio = pm.clone_rect(IntRect::from_xywh(L as i32 / 2 - 115, L as i32 / 2 - 105, 210, 210).unwrap()).unwrap();
                tira.draw_pixmap(i % 6 * 210, i / 6 * 210, medio.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                let n = ((t + cada) * 60.).round() as i32 - (t * 60.).round() as i32;
                for j in 0..n { g.avanzar(1. / 60., f(t + j as f32 / 60.)) }
                t += cada;
            }
            if let Ok(carpeta) = std::env::var("HOJA") { tira.save_png(format!("{carpeta}/{nombre}.png")).unwrap() }
        }
    }
}
