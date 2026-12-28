//! Lo que alguien intentó sin tener permiso queda en el registro del servidor, sin repetirlo: una pantalla que se recarga no lo llena.
use super::Equipos;
use crate::util::ahora;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// La misma persona y la misma ruta se anotan una vez cada 10 minutos.
const CADA: i64 = 600;

/// Va en la respuesta de un proyecto que se negó: qué ruta era, con sus huecos («/api/datos/{id}»).
#[derive(Clone)]
pub struct SinPermiso(pub String);

#[derive(Default)]
pub struct Rechazos(Mutex<HashMap<(i64, String), i64>>);

impl Rechazos {
    fn toca(&self, persona: i64, que: &str, ya: i64) -> bool {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, t| *t > ya - CADA);
        let clave = (persona, que.to_string());
        if m.contains_key(&clave) {
            return false;
        }
        m.insert(clave, ya);
        true
    }
}

/// `camino`: la dirección de verdad, de donde sale el número del proyecto; `patron`: la ruta con sus huecos.
pub(super) async fn anotar(e: &Arc<Equipos>, p: &super::personas::Persona, metodo: &str, camino: &str, patron: &str) {
    let proyecto = camino.strip_prefix("/p/").or_else(|| camino.strip_prefix("/api/equipos/proyectos/")).and_then(|x| x.split('/').next()).and_then(|x| x.parse::<i64>().ok());
    let que = format!("{}{metodo} {patron}", proyecto.map(|n| format!("proyecto {n} · ")).unwrap_or_default());
    if e.rechazos.toca(p.id, &que, ahora()) {
        super::servidor::anotar(e, &p.nombre, "Intento sin permiso", que, serde_json::Value::Null).await;
    }
}

/// Los correos distintos que se anotan desde una misma dirección cada 10 minutos: quien prueba miles no llena el registro.
const CORREOS: usize = 20;

pub(super) async fn entrada(e: &Arc<Equipos>, direccion: &str, correo: &str) {
    if let Some(sigue) = e.rechazos.entrada(direccion, correo, ahora()) {
        let d = if sigue { serde_json::json!({"correo": correo}) } else { serde_json::json!({"correo": correo, "y_mas": "Hay más desde la misma dirección: no se anotan durante 10 minutos."}) };
        super::servidor::anotar(e, "", "Entrada rechazada", String::new(), d).await;
    }
}

impl Rechazos {
    /// ¿Se anota? Y si se anota, ¿se anotará el siguiente?
    fn entrada(&self, direccion: &str, correo: &str, ya: i64) -> Option<bool> {
        let de = format!("{direccion} ");
        let n = self.0.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|((p, que), t)| *p == 0 && **t > ya - CADA && que.starts_with(&de)).count();
        (n < CORREOS && self.toca(0, &format!("{de}{correo}"), ya)).then_some(n + 1 < CORREOS)
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn quien_prueba_miles_de_correos_no_llena_el_registro() {
        let r = super::Rechazos::default();
        let anotadas: Vec<bool> = (0..500).filter_map(|i| r.entrada("9.9.9.9", &format!("p{i}@x.org"), 1000)).collect();
        assert!(anotadas.len() == super::CORREOS && !anotadas[super::CORREOS - 1] && anotadas[0]);
        assert_eq!(r.entrada("8.8.8.8", "p1@x.org", 1000), Some(true), "desde otro sitio se sigue anotando");
        assert_eq!(r.entrada("8.8.8.8", "p1@x.org", 1001), None);
        assert_eq!(r.entrada("9.9.9.9", "p900@x.org", 1000 + super::CADA), Some(true));
    }

    #[test]
    fn una_vez_cada_diez_minutos() {
        let r = super::Rechazos::default();
        assert!(r.toca(1, "GET /api/datos", 1000));
        assert!(!r.toca(1, "GET /api/datos", 1000 + super::CADA - 1));
        assert!(r.toca(2, "GET /api/datos", 1001) && r.toca(1, "PUT /api/datos", 1001));
        assert!(r.toca(1, "GET /api/datos", 1000 + super::CADA));
        assert_eq!(r.0.lock().unwrap().len(), 3);
    }
}
