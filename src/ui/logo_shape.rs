//! Geometría del logotipo (anillo con tres barras de onda) y del icono, sin dependencias: la usan la
//! app (`widgets::logo`, icono de ventana y bandeja), el instalador (`installer/ui`, que incluye este
//! archivo con `#[path]`) e `installer/make_icon.py`, que repite las mismas medidas.

/// Radio del anillo en una rejilla de 64 px centrada.
pub const LOGO_RING: f32 = 28.0;
/// Medio grosor del anillo y de las barras.
pub const LOGO_HW: f32 = 3.0;
/// Barras: (x, media altura sin contar la punta redondeada).
pub const LOGO_BARS: [(f32, f32); 3] = [(-11.0, 7.0), (0.0, 14.0), (11.0, 10.0)];

/// Cobertura (0..1) del logotipo en el punto (dx, dy) de la rejilla de 64 px, con `aa` px de
/// suavizado.
pub fn logo_coverage(dx: f32, dy: f32, aa: f32) -> f32 {
    let cov = |dist: f32| (0.5 - dist / aa).clamp(0.0, 1.0);
    let d = (dx * dx + dy * dy).sqrt();
    let mut a = cov((d - LOGO_RING).abs() - LOGO_HW);
    for (x, h) in LOGO_BARS {
        // Distancia a un segmento vertical: barra con puntas redondeadas.
        let ey = (dy.abs() - h).max(0.0);
        a = a.max(cov(((dx - x).powi(2) + ey * ey).sqrt() - LOGO_HW));
    }
    a
}

/// Un píxel RGBA del icono en la rejilla de 64 px: cuadrado redondeado negro (degradado suave de
/// arriba abajo, borde gris) con el logotipo blanco encima.
pub fn icon_pixel(dx: f32, dy: f32, aa: f32) -> [u8; 4] {
    const HALF: f32 = 31.0;
    const RADIUS: f32 = 14.0;
    // Distancia con signo al cuadrado redondeado.
    let (qx, qy) = (dx.abs() - (HALF - RADIUS), dy.abs() - (HALF - RADIUS));
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - RADIUS;
    let shape = (0.5 - outside / aa).clamp(0.0, 1.0);
    let border = (0.5 - (outside + 1.25).abs() / aa + 0.75).clamp(0.0, 1.0);
    let t = (dy + HALF) / (2.0 * HALF);
    let bg = 0x22 as f32 * (1.0 - t) + 0x0c as f32 * t;
    let base = bg + (0x3a as f32 - bg) * border;
    // El logotipo, algo más pequeño que la rejilla para dejar aire dentro del cuadrado.
    const SCALE: f32 = 0.72;
    let mark = logo_coverage(dx / SCALE, dy / SCALE, aa / SCALE);
    let v = (base + (0xee as f32 - base) * mark).round() as u8;
    [v, v, v, (shape * 255.0).round() as u8]
}

/// Icono RGBA de `n`×`n` píxeles.
pub fn icon_rgba(n: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; n * n * 4];
    let k = n as f32 / 64.0;
    let c = (n as f32 - 1.0) / 2.0;
    for y in 0..n {
        for x in 0..n {
            let i = (y * n + x) * 4;
            rgba[i..i + 4].copy_from_slice(&icon_pixel((x as f32 - c) / k, (y as f32 - c) / k, 1.0 / k));
        }
    }
    rgba
}
