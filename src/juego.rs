//! Detecta si la ventana activa es un juego, para ocultarse y dejarle su propio cursor.
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Registry::*, Threading::*}, UI::WindowsAndMessaging::*};

/// `None` mientras no hay ventana activa (al cambiar de una a otra).
pub fn activo() -> Option<bool> {
    unsafe {
        let v = GetForegroundWindow();
        if v.is_null() { return None }
        let ruta = ruta_de(v);
        // Escritorio, Alt+Tab y menú Inicio también ocupan toda la pantalla.
        if ruta.contains(r":\windows\") { return Some(false) }
        Some(pantalla_completa(v) || carpeta_de_juego(&ruta) || conocido_por_windows(&ruta))
    }
}

fn carpeta_de_juego(ruta: &str) -> bool {
    [r"\steamapps\common\", r"\epic games\", r"\xboxgames\", r"\ea games\", r"\riot games\", r"\gog games\"].iter().any(|c| ruta.contains(c))
        && ![r"\wallpaper_engine\", r"\lossless scaling\", r"\driver booster", r"\epic games\launcher\", r"\riot client\"].iter().any(|c| ruta.contains(c))
}

/// Una ventana maximizada normal conserva su barra de título; una a pantalla completa no.
unsafe fn pantalla_completa(v: HWND) -> bool {
    unsafe {
        let mut r: RECT = zeroed();
        let mut m: MONITORINFO = zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        GetWindowLongW(v, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION
            && GetWindowRect(v, &mut r) != 0
            && GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m) != 0
            && r.left <= m.rcMonitor.left && r.top <= m.rcMonitor.top
            && r.right >= m.rcMonitor.right && r.bottom >= m.rcMonitor.bottom
    }
}

/// Ruta del programa en minúsculas; vacía si Windows no deja verla.
unsafe fn ruta_de(v: HWND) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(v, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return String::new() }
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let bien = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        if bien { String::from_utf16_lossy(&b[..n as usize]).to_lowercase() } else { String::new() }
    }
}

/// La Barra de juegos de Windows apunta aquí cada juego que reconoce.
fn conocido_por_windows(ruta: &str) -> bool {
    let ancho = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let mut raiz = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, ancho(r"System\GameConfigStore\Children").as_ptr(), 0, KEY_READ, &mut raiz) != 0 { return false }
        let valor = ancho("MatchedExeFullPath");
        let mut hallado = false;
        for i in 0.. {
            let mut hija = [0u16; 256];
            let mut n = hija.len() as u32;
            if RegEnumKeyExW(raiz, i, hija.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) != 0 { break }
            let mut b = [0u16; 1024];
            let mut bytes = size_of_val(&b) as u32;
            if RegGetValueW(raiz, hija.as_ptr(), valor.as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut bytes) == 0
                && String::from_utf16_lossy(&b[..(bytes as usize / 2).saturating_sub(1)]).to_lowercase() == ruta { hallado = true; break }
        }
        RegCloseKey(raiz);
        hallado
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carpetas() {
        for (ruta, es) in [
            (r"c:\program files (x86)\steam\steamapps\common\dungeon defenders 2\dundef2\binaries\win64\dundefgame.exe", true),
            (r"c:\program files\epic games\returntomoria\moria.exe", true),
            (r"c:\program files (x86)\steam\steamapps\common\wallpaper_engine\ui32.exe", false),
            (r"c:\program files (x86)\epic games\launcher\portal\epicgameslauncher.exe", false),
            (r"c:\program files (x86)\steam\steam.exe", false),
            (r"c:\program files\google\chrome\application\chrome.exe", false),
            ("", false),
        ] { assert_eq!(carpeta_de_juego(ruta), es, "{ruta}"); }
        assert!(!conocido_por_windows(""));
    }
}
