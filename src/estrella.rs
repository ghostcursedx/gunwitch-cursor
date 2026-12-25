//! El puntero de estrella: tres cursores animados que reemplazan a flecha, mano y texto mientras vive `Estrella`.
use std::f32::consts::{PI, TAU};
use tiny_skia::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CUADROS: usize = 16;

#[derive(Clone, Copy)]
pub enum Tipo { Normal, Mano, Texto }

pub struct Estrella;

impl Estrella {
    pub fn poner(escala: f32) -> Self {
        let lado = (48. * escala).round() as u32;
        for (id, tipo) in [(OCR_NORMAL, Tipo::Normal), (OCR_HAND, Tipo::Mano), (OCR_IBEAM, Tipo::Texto)] {
            // Windows solo carga cursores animados desde un archivo.
            let ruta = std::env::temp_dir().join(format!("gunwitch-{}.ani", tipo as u32));
            if std::fs::write(&ruta, ani(tipo, lado)).is_err() { continue }
            let nombre: Vec<u16> = ruta.to_string_lossy().encode_utf16().chain([0]).collect();
            unsafe {
                // LoadCursorFromFileW lo encogería a 32 px.
                let c = LoadImageW(std::ptr::null_mut(), nombre.as_ptr(), IMAGE_CURSOR, lado as i32, lado as i32, LR_LOADFROMFILE);
                if !c.is_null() { SetSystemCursor(c, id); }
            }
            let _ = std::fs::remove_file(&ruta);
        }
        Estrella
    }
}

/// Radio, en píxeles lógicos, de lo que dibuja `cuadro` para el puntero que se ve ahora.
pub fn radio() -> f32 {
    unsafe {
        let mut i: CURSORINFO = std::mem::zeroed();
        i.cbSize = size_of::<CURSORINFO>() as u32;
        GetCursorInfo(&mut i);
        let es = |id| i.hCursor == LoadCursorW(std::ptr::null_mut(), id);
        if es(IDC_HAND) { 24. } else if es(IDC_IBEAM) { 12. } else { 20. }
    }
}

impl Drop for Estrella {
    /// Windows vuelve a cargar los cursores que el usuario tiene configurados.
    fn drop(&mut self) { unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0); } }
}

fn tinta(r: u8, g: u8, b: u8, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, (a.clamp(0., 1.) * 255.) as u8);
    p
}

fn figura(x: f32, y: f32, radio: f32, puntas: usize, hueco: f32, giro: f32) -> Path {
    let mut b = PathBuilder::new();
    for i in 0..puntas * 2 {
        let (s, c) = (i as f32 * PI / puntas as f32 - PI / 2. + giro).sin_cos();
        let r = if i % 2 == 0 { radio } else { radio * hueco };
        if i == 0 { b.move_to(x + c * r, y + s * r) } else { b.line_to(x + c * r, y + s * r) }
    }
    b.close();
    b.finish().unwrap()
}

/// Un cuadro, sobre un lienzo de 48x48 con el punto activo en el centro.
fn cuadro(tipo: Tipo, i: usize, lado: u32) -> Pixmap {
    let mut pm = Pixmap::new(lado, lado).unwrap();
    let e = lado as f32 / 48.;
    let tr = Transform::from_scale(e, e);
    let f = i as f32 / CUADROS as f32;
    let latido = (f * TAU).sin();
    let borde = Stroke { width: 3., line_join: LineJoin::Round, ..Default::default() };
    let mut pinta = |p: &Path, t: &Paint| pm.fill_path(p, t, FillRule::Winding, tr, None);
    match tipo {
        Tipo::Texto => {
            // La barrita de siempre, con un destello que la recorre.
            let mut b = PathBuilder::new();
            for (x, y, w, h) in [(22.9, 13., 2.2, 22.), (19.5, 12., 9., 2.2), (19.5, 33.8, 9., 2.2)] {
                b.push_rect(Rect::from_xywh(x, y, w, h).unwrap());
            }
            let p = b.finish().unwrap();
            pinta(&figura(24., 12. + 24. * f, 6. * (f * PI).sin() + 0.1, 4, 0.3, 0.), &tinta(255, 240, 170, 0.9));
            pm.stroke_path(&p, &tinta(80, 40, 10, 1.), &borde, tr, None);
            pm.fill_path(&p, &tinta(255, 205, 70, 1.), FillRule::Winding, tr, None);
        }
        _ => {
            let mano = matches!(tipo, Tipo::Mano);
            // La normal se balancea y late; sobre un enlace crece y gira. Un quinto de vuelta por ciclo no deja salto.
            let (radio, giro) = if mano { (15. + 1.8 * latido, f * TAU / 5.) } else { (11.5 + latido, 0.22 * latido) };
            pinta(&figura(24., 24., radio + 7., if mano { 10 } else { 5 }, 0.5, giro), &tinta(255, 215, 90, 0.2 + 0.1 * latido));
            let p = figura(24., 24., radio, 5, 0.48, giro);
            pm.stroke_path(&p, &tinta(80, 40, 10, 1.), &borde, tr, None);
            pm.fill_path(&p, &tinta(255, 200, 55, 1.), FillRule::Winding, tr, None);
            pm.fill_path(&figura(24., 24., radio * 0.6, 5, 0.48, giro), &tinta(255, 246, 190, 1.), FillRule::Winding, tr, None);
            // Destellos que nacen y se apagan alrededor.
            for k in 0..if mano { 4 } else { 3 } {
                let v = (f + k as f32 / 3.).fract();
                let (s, c) = (k as f32 * 2.3 + 0.7).sin_cos();
                let r = 13. + 7. * v;
                pm.fill_path(&figura(24. + c * r, 24. + s * r, 4. * (v * PI).sin() + 0.1, 4, 0.3, 0.), &tinta(255, 255, 255, 1.), FillRule::Winding, tr, None);
            }
        }
    }
    pm
}

/// Archivo .ani: un RIFF con la cabecera `anih` y un .cur por cuadro.
fn ani(tipo: Tipo, lado: u32) -> Vec<u8> {
    let trozo = |id: &[u8], datos: &[u8]| {
        let mut v = [id, &(datos.len() as u32).to_le_bytes(), datos].concat();
        if v.len() % 2 == 1 { v.push(0) }
        v
    };
    let mut fram = b"fram".to_vec();
    for i in 0..CUADROS {
        let pm = cuadro(tipo, i, lado);
        let mascara = lado.div_ceil(32) * 4 * lado; // vacía: la transparencia va en el canal alfa
        let mut cur: Vec<u8> = [0u16, 2, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
        // Un lado de 256 se escribe como 0.
        cur.extend([lado as u8, lado as u8, 0, 0]);
        cur.extend([lado as u16 / 2, lado as u16 / 2].iter().flat_map(|n| n.to_le_bytes()));
        cur.extend([40 + lado * lado * 4 + mascara, 22, 40, lado, lado * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        for y in (0..lado).rev() {
            for x in 0..lado {
                let c = pm.pixel(x, y).unwrap().demultiply();
                cur.extend([c.blue(), c.green(), c.red(), c.alpha()]);
            }
        }
        cur.resize(cur.len() + mascara as usize, 0);
        fram.extend(trozo(b"icon", &cur));
    }
    // Tamaño, cuadros, pasos, cuatro campos sin uso, ritmo en 1/60 s y "los cuadros son iconos".
    let anih: Vec<u8> = [36, CUADROS as u32, CUADROS as u32, 0, 0, 0, 0, 5, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    trozo(b"RIFF", &[b"ACON".to_vec(), trozo(b"anih", &anih), trozo(b"LIST", &fram)].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows acepta los archivos. No cambia ningún cursor del sistema.
    #[test]
    fn cursores_validos() {
        for lado in [48, 72, 120] {
            for tipo in [Tipo::Normal, Tipo::Mano, Tipo::Texto] {
                let ruta = std::env::temp_dir().join(format!("gunwitch-prueba-{lado}-{}.ani", tipo as u32));
                std::fs::write(&ruta, ani(tipo, lado)).unwrap();
                let nombre: Vec<u16> = ruta.to_string_lossy().encode_utf16().chain([0]).collect();
                unsafe {
                    let c = LoadCursorFromFileW(nombre.as_ptr());
                    assert!(!c.is_null(), "{lado}");
                    DestroyCursor(c);
                }
                std::fs::remove_file(ruta).unwrap();
            }
        }
        if let Ok(carpeta) = std::env::var("HOJA") {
            let mut tira = Pixmap::new(96 * 8, 96 * 3).unwrap();
            tira.fill(Color::from_rgba8(150, 175, 190, 255));
            for (f, tipo) in [Tipo::Normal, Tipo::Mano, Tipo::Texto].into_iter().enumerate() {
                for i in 0..8 {
                    tira.draw_pixmap(i as i32 * 96, f as i32 * 96, cuadro(tipo, i * 2, 96).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                }
            }
            tira.save_png(format!("{carpeta}/estrella.png")).unwrap();
        }
    }
}
