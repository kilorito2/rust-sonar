//! Lista de prioridad de dispositivos: qué salida (o qué micro) se usa de todos los que el usuario ha
//! puesto en orden. Lógica pura, sin Windows, para poder probar cada caso.
//!
//! - Gana el primero de la lista que esté conectado; al volver uno mejor, se vuelve a él.
//! - Sin ninguno de la lista conectado se usa otro real, si el usuario no lo ha apagado (`spare`).
//! - `None` al principio es «Predeterminado de Windows».
//! - Un dispositivo que no se puede abrir (ocupado en exclusiva, driver a medias) se salta un rato.
//! - Un USB en otro puerto cambia de ID: si falta el ID se busca por el nombre que tenía.

use crate::state::DeviceInfo;
use crate::virtual_devices as vdev;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

/// Cuánto se aparta un dispositivo que no se ha podido abrir.
pub const RETRY_AFTER: Duration = Duration::from_secs(10);

/// Qué quiere el usuario: el orden y lo que nunca se puede usar (nuestros dispositivos virtuales).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    /// La primera opción es «Predeterminado de Windows».
    pub auto: bool,
    /// Sin ninguno de la lista conectado, usar cualquier otro real en vez de quedarse en silencio.
    pub spare: bool,
    /// IDs en orden de preferencia.
    pub order: Vec<String>,
    pub forbidden: Vec<String>,
    /// Último nombre conocido de cada ID.
    pub names: BTreeMap<String, String>,
}

/// Dispositivos que no se han podido abrir hace poco.
#[derive(Default)]
pub struct Cooling(HashMap<String, Instant>);

impl Cooling {
    pub fn add(&mut self, id: &str) {
        self.0.insert(id.to_string(), Instant::now() + RETRY_AFTER);
    }
    pub fn contains(&self, id: &str) -> bool {
        self.0.get(id).is_some_and(|t| *t > Instant::now())
    }
    /// Olvida los que ya no están conectados.
    pub fn keep_connected(&mut self, devices: &[DeviceInfo]) {
        self.0.retain(|id, _| devices.iter().any(|d| &d.id == id));
    }
    /// Quita los que ya pueden volver a intentarse; true si había alguno.
    pub fn expire(&mut self) -> bool {
        let before = self.0.len();
        self.0.retain(|_, t| *t > Instant::now());
        self.0.len() != before
    }
}

/// «Altavoces (2- Arctis 7)» y «Altavoces (Arctis 7)» son el mismo aparato en otro puerto USB:
/// Windows antepone un número a la segunda copia del driver.
pub fn base_name(name: &str) -> String {
    match name.split_once(" (") {
        Some((kind, rest)) => {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let rest = if digits > 0 { rest[digits..].strip_prefix("- ").unwrap_or(rest) } else { rest };
            format!("{kind} ({rest}")
        }
        None => name.to_string(),
    }
}

/// Aparatos que traen sonido sin ser para escuchar o hablar por ellos: mandos, monitores y teles,
/// salidas digitales, webcams, la mezcla estéreo y el micro de llamadas de unos Bluetooth (al usarlo,
/// los auriculares bajan de calidad). Recién conectados no se ponen solos; a mano se pueden elegir.
pub fn is_incidental(name: &str) -> bool {
    const NAMES: [&str; 24] = [
        "controller", "controlador inalámbrico", "gamepad", "dualsense", "dualshock", "joystick",
        "nvidia high definition", "nvidia hdmi", "amd high definition", "amd hdmi", "display audio", "audio de pantalla", "hdmi", "displayport",
        "digital output", "salida digital", "s/pdif", "spdif",
        "webcam", "camera", "cámara",
        "stereo mix", "mezcla estéreo", "hands-free",
    ];
    let n = name.to_lowercase();
    NAMES.iter().any(|k| n.contains(k))
}

/// El dispositivo conectado que corresponde a un ID guardado: por ID o, si ya no existe, el único que
/// tenga el mismo nombre (con dos iguales no se adivina).
pub fn find<'a>(id: &str, devices: &'a [DeviceInfo], order: &[String], names: &BTreeMap<String, String>) -> Option<&'a DeviceInfo> {
    if let Some(d) = devices.iter().find(|d| d.id == id) {
        return Some(d);
    }
    let name = base_name(names.get(id)?);
    let mut same = devices.iter().filter(|d| base_name(&d.name) == name && !order.contains(&d.id) && !vdev::is_virtual_cable(&d.name));
    same.next().filter(|_| same.next().is_none())
}

/// El dispositivo que hay que usar ahora mismo. `current` es el que está en marcha y `default` el
/// predeterminado de Windows.
pub fn pick(wish: &Wish, devices: &[DeviceInfo], default: Option<&str>, current: Option<&str>, cooling: &Cooling) -> Option<DeviceInfo> {
    let allowed = |d: &&DeviceInfo| !wish.forbidden.contains(&d.id);
    let ready = |d: &&DeviceInfo| allowed(d) && !cooling.contains(&d.id);
    let by_id = |id: &str| devices.iter().find(|d| d.id == id);
    let listed = || wish.order.iter().filter_map(|id| find(id, devices, &wish.order, &wish.names));

    let real = |d: &&DeviceInfo| ready(d) && !vdev::is_virtual_cable(&d.name);
    let any_real = || {
        let candidates: Vec<DeviceInfo> = devices.iter().filter(ready).cloned().collect();
        vdev::pick_real(&candidates, &wish.forbidden, None)
            .or_else(|| vdev::pick_real(devices, &wish.forbidden, None))
            .and_then(|id| by_id(&id))
    };

    let chosen = if wish.auto {
        // Con Rust Sonar en marcha el predeterminado suele ser uno de sus dispositivos virtuales, que
        // no vale: entonces se sigue con lo que ya suena, luego la lista y por último se busca uno real.
        default
            .and_then(by_id)
            .filter(real)
            .or_else(|| current.and_then(by_id).filter(ready))
            .or_else(|| listed().find(ready))
            .or_else(any_real)
    } else {
        // Si todos los conectados han fallado hace poco, se insiste con el preferido.
        listed().find(ready).or_else(|| listed().find(allowed)).or_else(|| {
            // No hay ninguno de los suyos: el que diga Windows, el que ya suena o cualquiera real.
            let spare = || default.and_then(by_id).filter(real).or_else(|| current.and_then(by_id).filter(real)).or_else(any_real);
            wish.spare.then(spare).flatten()
        })
    };
    chosen.cloned()
}

/// Con «Predeterminado de Windows» no hay lista que diga a cuál volver: recuerda el que se estaba
/// usando cuando se desenchufó, para regresar a él al reconectarlo.
#[derive(Default)]
pub struct Home(Option<DeviceInfo>);

impl Home {
    fn connected<'a>(&self, devices: &'a [DeviceInfo]) -> Option<&'a DeviceInfo> {
        let h = self.0.as_ref()?;
        find(&h.id, devices, &[], &BTreeMap::from([(h.id.clone(), h.name.clone())]))
    }

    /// Como `pick`, contando con el recordado. `target` es el que estaba en uso.
    pub fn pick(&mut self, wish: &Wish, devices: &[DeviceInfo], default: Option<&str>, target: Option<&DeviceInfo>, cooling: &Cooling) -> Option<DeviceInfo> {
        if !wish.auto {
            self.0 = None;
        } else if let Some(t) = target.filter(|t| !devices.iter().any(|d| d.id == t.id)) {
            // Si también se va el de reserva, al que hay que volver sigue siendo el primero.
            if self.0.is_none() || self.connected(devices).is_some() {
                self.0 = Some(t.clone());
            }
        }
        let home = self.connected(devices).filter(|d| !cooling.contains(&d.id)).map(|d| d.id.as_str());
        let chosen = pick(wish, devices, default, home.or(target.map(|t| t.id.as_str())), cooling);
        // Elegido en Windows: manda sobre el recordado.
        if chosen.as_ref().is_some_and(|c| Some(c.id.as_str()) == default && Some(c.id.as_str()) != home) {
            self.0 = None;
        }
        chosen
    }
}

/// Mueve la opción `i` un puesto (−1 sube, +1 baja). `None` («Predeterminado de Windows») solo tiene
/// sentido en cabeza: al adelantarla otra, desaparece.
pub fn shift(list: &mut Vec<Option<String>>, i: usize, by: isize) {
    let j = i as isize + by;
    if i < list.len() && (0..list.len() as isize).contains(&j) {
        list.swap(i, j as usize);
        normalize(list);
    }
}

/// Sin repetidos ni vacíos, y «Predeterminado de Windows» solo en cabeza.
pub fn normalize(list: &mut Vec<Option<String>>) {
    let mut seen: Vec<Option<String>> = Vec::new();
    for (i, x) in std::mem::take(list).into_iter().enumerate() {
        let x = x.filter(|id| !id.is_empty());
        if (x.is_some() || i == 0) && !seen.contains(&x) {
            seen.push(x);
        }
    }
    *list = seen;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devs(list: &[(&str, &str)]) -> Vec<DeviceInfo> {
        list.iter().map(|(id, name)| DeviceInfo { id: id.to_string(), name: name.to_string() }).collect()
    }
    fn wish(order: &[&str]) -> Wish {
        Wish { order: order.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }
    fn all() -> Vec<DeviceInfo> {
        devs(&[("hs", "Altavoces (Arctis 7)"), ("mon", "LG (NVIDIA)"), ("spk", "Altavoces (Realtek)"), ("game", "Rust Sonar - Juego (VB-Audio Hi-Fi Cable)")])
    }
    fn chosen(w: &Wish, d: &[DeviceInfo], default: Option<&str>, current: Option<&str>) -> Option<String> {
        pick(w, d, default, current, &Cooling::default()).map(|d| d.id)
    }

    #[test]
    fn uses_the_best_connected_one_and_goes_back() {
        let w = wish(&["hs", "mon", "spk"]);
        let mut d = all();
        assert_eq!(chosen(&w, &d, None, None).as_deref(), Some("hs"));
        d.remove(0);
        assert_eq!(chosen(&w, &d, None, Some("hs")).as_deref(), Some("mon"));
        d.remove(0);
        assert_eq!(chosen(&w, &d, None, Some("mon")).as_deref(), Some("spk"));
        assert_eq!(chosen(&w, &all(), None, Some("spk")).as_deref(), Some("hs"), "vuelve al preferido");
    }

    #[test]
    fn never_uses_something_you_did_not_list() {
        assert_eq!(chosen(&wish(&["hs"]), &all()[1..], Some("spk"), None), None);
        assert_eq!(chosen(&wish(&["hs"]), &[], None, None), None);
    }

    #[test]
    fn controllers_and_monitors_are_not_headphones() {
        for n in [
            "Altavoces (Wireless Controller)", "Micrófono (DualSense Wireless Controller)", "LG ULTRAGEAR (NVIDIA High Definition Audio)",
            "DELL (Intel(R) Display Audio)", "TV (AMD High Definition Audio Device)", "Realtek Digital Output (Realtek(R) Audio)",
            "Micrófono (HD Pro Webcam C920)", "Mezcla estéreo (Realtek(R) Audio)", "Auriculares (WH-1000XM4 Hands-Free AG Audio)",
        ] {
            assert!(is_incidental(n), "{n}");
        }
        for n in [
            "Auriculares (Arctis Nova 7)", "Altavoces (High Definition Audio Device)", "Micrófono (High Definition Audio Device)", "Altavoces (Realtek(R) Audio)",
            "Auriculares (WH-1000XM4 Stereo)", "Micrófono (Blue Yeti)", "Headset Microphone (HyperX Cloud II)", "Speakers (USB Audio Device)",
        ] {
            assert!(!is_incidental(n), "{n}");
        }
    }

    #[test]
    fn with_none_of_yours_connected_any_real_one_will_do() {
        let mut w = wish(&["hs"]);
        w.spare = true;
        w.forbidden = vec!["game".into()];
        let gone = &all()[1..];
        assert_eq!(chosen(&w, gone, Some("game"), Some("hs")).as_deref(), Some("mon"));
        assert_eq!(chosen(&w, gone, Some("game"), Some("spk")).as_deref(), Some("spk"), "no va saltando de uno a otro");
        assert_eq!(chosen(&w, gone, Some("spk"), Some("hs")).as_deref(), Some("spk"), "el de Windows, si es real");
        assert_eq!(chosen(&w, &all(), Some("spk"), Some("spk")).as_deref(), Some("hs"), "al volver, el tuyo");
        assert_eq!(chosen(&w, &all()[3..], Some("game"), None), None, "nunca uno virtual");
        // Uno que no se deja abrir sigue siendo el tuyo: solo cuenta que esté desenchufado.
        let mut c = Cooling::default();
        c.add("hs");
        assert_eq!(pick(&w, &all(), None, Some("hs"), &c).unwrap().id, "hs");
        c.add("mon");
        assert_eq!(pick(&w, gone, None, None, &c).unwrap().id, "spk", "la reserva tampoco insiste con uno que falla");
    }

    #[test]
    fn windows_default_goes_back_to_the_one_you_unplugged() {
        let w = Wish { auto: true, ..Default::default() };
        let (d, c) = (all(), Cooling::default());
        let mut home = Home::default();
        let mut step = |devices: &[DeviceInfo], default: &str, target: &str| {
            let t = d.iter().find(|x| x.id == target);
            home.pick(&w, devices, Some(default), t, &c).map(|x| x.id).unwrap_or_default()
        };
        assert_eq!(step(&d, "game", "hs"), "hs");
        assert_eq!(step(&d[1..], "game", "hs"), "mon");
        assert_eq!(step(&d[2..], "game", "mon"), "spk", "se va también la reserva");
        assert_eq!(step(&d[1..], "game", "spk"), "spk");
        // Vuelve por otro puerto USB, con otro ID.
        let mut moved = d.clone();
        moved[0] = DeviceInfo { id: "hs2".into(), name: "Altavoces (2- Arctis 7)".into() };
        assert_eq!(step(&moved, "game", "spk"), "hs2");
        assert_eq!(step(&d, "game", "spk"), "hs", "vuelve al tuyo");
        // Si mientras tanto se elige otro en Windows, ese es el bueno.
        assert_eq!(step(&d[1..], "spk", "hs"), "spk");
        assert_eq!(step(&d, "game", "spk"), "spk");
    }

    /// Un dispositivo virtual en la lista se capturaría a sí mismo en bucle.
    #[test]
    fn our_virtual_devices_are_skipped() {
        let mut w = wish(&["game", "spk"]);
        w.forbidden = vec!["game".into()];
        assert_eq!(chosen(&w, &all(), None, None).as_deref(), Some("spk"));
        w.order.pop();
        assert_eq!(chosen(&w, &all(), None, None), None);
        w.auto = true;
        assert_eq!(chosen(&w, &all(), Some("game"), None).as_deref(), Some("hs"));
    }

    #[test]
    fn one_that_will_not_open_is_skipped_for_a_while() {
        let w = wish(&["hs", "mon"]);
        let mut c = Cooling::default();
        c.add("hs");
        assert_eq!(pick(&w, &all(), None, None, &c).unwrap().id, "mon");
        c.add("mon");
        assert_eq!(pick(&w, &all(), None, None, &c).unwrap().id, "hs", "si fallan todos, se insiste");
        assert!(!c.expire());
        c.0.values_mut().for_each(|t| *t = Instant::now());
        assert!(c.expire() && !c.expire());
        assert_eq!(pick(&w, &all(), None, Some("mon"), &c).unwrap().id, "hs");
    }

    #[test]
    fn windows_default_first() {
        let mut w = wish(&["mon"]);
        w.auto = true;
        assert_eq!(chosen(&w, &all(), Some("spk"), Some("hs")).as_deref(), Some("spk"), "manda Windows si es real");
        assert_eq!(chosen(&w, &all(), Some("game"), Some("spk")).as_deref(), Some("spk"), "no salta al poner Juego de predeterminado");
        assert_eq!(chosen(&w, &all(), Some("game"), None).as_deref(), Some("mon"));
        assert_eq!(chosen(&w, &all(), None, Some("quitado")).as_deref(), Some("mon"));
        w.order.clear();
        assert_eq!(chosen(&w, &all(), Some("game"), None).as_deref(), Some("hs"), "busca unos reales");
        assert_eq!(chosen(&w, &all()[3..], Some("game"), None), None);
    }

    #[test]
    fn same_headset_in_another_usb_port_is_recognised() {
        let mut w = wish(&["viejo", "spk"]);
        w.names.insert("viejo".into(), "Altavoces (Arctis 7)".into());
        let d = devs(&[("nuevo", "Altavoces (2- Arctis 7)"), ("spk", "Altavoces (Realtek)")]);
        assert_eq!(chosen(&w, &d, None, None).as_deref(), Some("nuevo"));
        let twins = devs(&[("a", "Altavoces (2- Arctis 7)"), ("b", "Altavoces (3- Arctis 7)"), ("spk", "Altavoces (Realtek)")]);
        assert_eq!(chosen(&w, &twins, None, None).as_deref(), Some("spk"), "con dos iguales no se adivina");
        w.order.push("nuevo".into());
        assert_eq!(chosen(&w, &d, None, None).as_deref(), Some("spk"), "ese ya tiene su puesto");
        assert_eq!(base_name("Altavoces (12- X)"), "Altavoces (X)");
        assert_eq!(base_name("Altavoces (7.1 Surround)"), "Altavoces (7.1 Surround)");
        assert_eq!(base_name("Realtek"), "Realtek");
    }

    #[test]
    fn reordering_keeps_windows_default_only_on_top() {
        let l = |v: &[&str]| v.iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect::<Vec<_>>();
        let mut a = l(&["a", "b", "c"]);
        shift(&mut a, 2, -1);
        assert_eq!(a, l(&["a", "c", "b"]));
        shift(&mut a, 0, -1);
        shift(&mut a, 2, 1);
        shift(&mut a, 9, -1);
        assert_eq!(a, l(&["a", "c", "b"]), "fuera de los bordes no hace nada");
        let mut a = l(&["", "b", "c"]);
        shift(&mut a, 1, -1);
        assert_eq!(a, l(&["b", "c"]));
        let mut a = l(&["a", "", "a", "b"]);
        normalize(&mut a);
        assert_eq!(a, l(&["a", "b"]));
    }
}
