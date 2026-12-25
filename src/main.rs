//! Gunwitch que vuela junto al puntero. Abrir el programa otra vez lo cierra.
#![windows_subsystem = "windows"]
mod bruja;
mod estrella;
mod juego;

use bruja::{Bruja, Entrada, CENTRO, LADO};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, time::{Duration, Instant}};
use tiny_skia::Pixmap;
use windows_sys::Win32::{
    Foundation::{POINT, SIZE},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
};

fn main() {
    let clase: Vec<u16> = "GunwitchCursor\0".encode_utf16().collect();
    unsafe {
        let abierta = FindWindowW(clase.as_ptr(), null());
        // Apagada a mano sigue apagada al reiniciar: el acceso de inicio la abre con --inicio y respeta esta marca.
        let marca = std::env::current_exe().unwrap_or_default().with_file_name("apagada");
        let inicio = std::env::args().any(|a| a == "--inicio");
        if !abierta.is_null() {
            if !inicio {
                let _ = std::fs::write(&marca, "");
                PostMessageW(abierta, WM_CLOSE, 0, 0);
            }
            return;
        }
        if inicio && marca.exists() { return }
        let _ = std::fs::remove_file(&marca);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let escala = GetDpiForSystem() as f32 / 96.;
        let lado = (LADO * escala) as i32;

        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = inst;
        wc.lpszClassName = clase.as_ptr();
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            clase.as_ptr(), clase.as_ptr(), WS_POPUP, 0, 0, lado, lado, null_mut(), null_mut(), inst, null(),
        );
        assert!(!hwnd.is_null());

        // Solo para la rueda: posición y botones se consultan en cada cuadro.
        let raton = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
        RegisterRawInputDevices(&raton, 1, size_of::<RAWINPUTDEVICE>() as u32);

        let dc = CreateCompatibleDC(null_mut());
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado, biHeight: -lado, biPlanes: 1, biBitCount: 32,
            ..zeroed()
        };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bmp.is_null());
        SelectObject(dc, bmp);
        let destino = std::slice::from_raw_parts_mut(bits as *mut u8, (lado * lado * 4) as usize);
        let mut pm = Pixmap::new(lado as u32, lado as u32).unwrap();

        let mut cur: POINT = zeroed();
        GetCursorPos(&mut cur);
        let mut g = Bruja::new(cur.x as f32 / escala, cur.y as f32 / escala);
        let mut antes = Instant::now();
        let mut al_frente = Instant::now();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let mut _estrella = Some(estrella::Estrella::poner(escala)); // al soltarla se restauran los cursores
        let (mut jugando, mut oculta, mut cerrando) = (false, false, false);
        let mut mirado = Instant::now();

        loop {
            let mut rueda = 0.;
            let mut msg: MSG = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_INPUT {
                    let mut ri: RAWINPUT = zeroed();
                    let mut tam = size_of::<RAWINPUT>() as u32;
                    let n = GetRawInputData(msg.lParam as _, RID_INPUT, &mut ri as *mut _ as _, &mut tam, size_of::<RAWINPUTHEADER>() as u32);
                    let b = ri.data.mouse.Anonymous.Anonymous;
                    if n != u32::MAX && b.usButtonFlags as u32 & RI_MOUSE_WHEEL as u32 != 0 {
                        rueda += b.usButtonData as i16 as f32 / 120.;
                    }
                }
                // Antes de cerrarse se va por el portal.
                if msg.message == WM_CLOSE { cerrando = true } else { DispatchMessageW(&msg); }
            }
            if IsWindow(hwnd) == 0 { return }

            if mirado.elapsed().as_millis() >= 250 {
                mirado = Instant::now();
                let ahora = juego::activo().unwrap_or(jugando);
                if ahora != jugando {
                    jugando = ahora;
                    if jugando {
                        _estrella = None;
                        g.irse();
                    } else {
                        _estrella = Some(estrella::Estrella::poner(escala));
                        GetCursorPos(&mut cur);
                        g = Bruja::new(cur.x as f32 / escala, cur.y as f32 / escala);
                        oculta = false;
                        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
            if cerrando {
                if oculta { return }
                _estrella = None;
                g.irse();
            }
            if oculta { std::thread::sleep(Duration::from_millis(250)); continue }

            let dt = antes.elapsed().as_secs_f32().clamp(0.001, 0.05);
            antes = Instant::now();
            GetCursorPos(&mut cur); // si falla (pantalla de bloqueo) queda la última posición
            let tecla = |v: u16| GetAsyncKeyState(v as i32) != 0;
            // GetAsyncKeyState lee el botón físico; respeta a quien los tiene invertidos.
            let (mut izq, mut der) = (tecla(VK_LBUTTON), tecla(VK_RBUTTON));
            if GetSystemMetrics(SM_SWAPBUTTON) != 0 { std::mem::swap(&mut izq, &mut der) }
            g.avanzar(dt, Entrada { x: cur.x as f32 / escala, y: cur.y as f32 / escala, izq, der, medio: tecla(VK_MBUTTON), rueda, radio: estrella::radio() });

            g.dibujar(&mut pm, escala);
            for (d, o) in destino.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
                d.copy_from_slice(&[o[2], o[1], o[0], o[3]]);
            }
            let pos = POINT { x: ((g.x - CENTRO) * escala) as i32, y: ((g.y - CENTRO) * escala) as i32 };
            let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, null_mut(), &pos, &SIZE { cx: lado, cy: lado }, dc, &POINT { x: 0, y: 0 }, 0, &mezcla, ULW_ALPHA);

            if g.fuera() {
                oculta = true;
                ShowWindow(hwnd, SW_HIDE);
            }

            // Los menús y otras ventanas "siempre visibles" lo taparían con el tiempo.
            if al_frente.elapsed().as_secs() >= 1 {
                al_frente = Instant::now();
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            // En calma bastan 30 cuadros por segundo; así gasta la mitad.
            use bruja::Estado::*;
            std::thread::sleep(Duration::from_millis(match g.estado { _ if g.en_portal() => 15, Dormida => 45, Quieta | Sueno => 30, _ => 15 }));
        }
    }
}
