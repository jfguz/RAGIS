//! Dos personas cambiando lo mismo: quien guarda lo que leyó hace un rato no borra, sin saberlo, lo que otra guardó después.
//! Se recuerda en memoria, por proyecto, quién cambió cada pieza y cuándo. Al reiniciar el servidor se olvida.
use super::personas::{Persona, Quien, DURACION};
use crate::util::{malo, sha256};
use axum::{
    body::{to_bytes, Body},
    extract::{MatchedPath, Request},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// La hora del servidor, en milisegundos: va en cada respuesta que lee.
pub const HORA: &str = "x-ragis-hora";
/// La hora de lo que la persona tenía delante al cambiarlo; «siempre», si ya vio el aviso y quiere guardar lo suyo.
pub const VISTO: &str = "x-ragis-visto";
/// Cuántas piezas se recuerdan como mucho en todo el servidor.
const MAXIMO: usize = 50_000;
/// Cómo se dice (se traduce como el resto de los mensajes).
pub const AVISOS: [&str; 3] = [
    "{quien} lo cambió hace un momento, después de que abrieras esta página.",
    "{quien} lo cambió hace {n} min, después de que abrieras esta página.",
    "{quien} lo cambió hace {n} h, después de que abrieras esta página.",
];

/// Qué distingue una pieza de otra cuando no basta la dirección: los campos que la nombran y los que se cambian sueltos
/// («*»: todos). Lo que no está aquí es una sola pieza por dirección.
const PIEZAS: [(&str, &[&str], &[&str]); 8] = [
    ("/api/codigos/segundas/{id}/acuerdo", &["unidad", "codigo"], &[]),
    ("/api/matrices/{id}/celda", &["documento", "columna"], &[]),
    ("/api/matrices/{id}", &[], &["*"]),
    ("/api/planes/{clase}", &["grupo", "clave"], &[]),
    ("/api/mapa/temas/nombre", &["documentos"], &[]),
    ("/api/mapa/categorias", &["matriz", "eje"], &[]),
    ("/api/documentos/{id}", &[], &["favorito", "lectura", "notas", "etiquetas"]),
    ("/api/ajustes", &[], &["*"]),
];

/// Lo que decide cada persona por su cuenta no choca con lo de otra, y avisar diría que la otra ya decidió.
fn compartida(ruta: &str) -> bool {
    !matches!(ruta, "/api/registros/{id}" | "/api/escribir/decision") && !ruta.split('/').any(|x| matches!(x, "segundo" | "pactado" | "sesgo"))
}

fn piezas(ruta: &str, camino: &str, cuerpo: Option<&Value>) -> Vec<String> {
    let (nombran, sueltos) = PIEZAS.iter().find(|p| p.0 == ruta).map_or((&[][..], &[][..]), |p| (p.1, p.2));
    let vacio = serde_json::Map::new();
    let campos = cuerpo.and_then(Value::as_object).unwrap_or(&vacio);
    let base = nombran.iter().fold(camino.to_string(), |a, k| format!("{a}#{}", campos.get(*k).map(Value::to_string).unwrap_or_default()));
    let mut v: Vec<String> = campos
        .keys()
        .filter(|k| !nombran.contains(&k.as_str()))
        .map(|k| if sueltos.contains(&"*") || sueltos.contains(&k.as_str()) { format!("{base}#{k}") } else { base.clone() })
        .collect();
    if v.is_empty() {
        v.push(base);
    }
    v.sort();
    v.dedup();
    v.truncate(200);
    v.into_iter().map(|k| if k.len() > 300 { sha256(k.as_bytes()) } else { k }).collect()
}

struct Cambio {
    hora: i64,
    persona: i64,
    nombre: String,
}

/// Lo que se apartó para una petición mientras se aplica, con lo que había antes por si no sale bien.
struct Apartado {
    hora: i64,
    antes: Vec<((i64, String), Option<Cambio>)>,
}

#[derive(Default)]
pub struct Choques {
    cambios: Mutex<HashMap<(i64, String), Cambio>>,
    reloj: Mutex<i64>,
}

/// El de un proyecto. Lo pone el servidor de equipos en cada petición.
#[derive(Clone)]
pub struct Libro {
    pub proyecto: i64,
    pub choques: Arc<Choques>,
}

impl Choques {
    /// Milisegundos, siempre hacia delante: de dos instantes se sabe cuál fue antes aunque sean del mismo milisegundo.
    pub fn hora(&self) -> i64 {
        let ya = (crate::util::ahora_ns() / 1_000_000) as i64;
        let mut ultima = self.reloj.lock().unwrap_or_else(|e| e.into_inner());
        *ultima = ya.max(*ultima + 1);
        *ultima
    }

    fn abrir(&self) -> MutexGuard<'_, HashMap<(i64, String), Cambio>> {
        self.cambios.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Aparta las piezas para esta persona o dice quién las cambió después de `visto`. Cuenta desde antes de aplicar el
    /// cambio: de dos que llegan a la vez, solo pasa una.
    fn apartar(&self, proyecto: i64, piezas: Vec<String>, q: &Persona, visto: Option<i64>) -> Result<Apartado, (String, i64)> {
        let hora = self.hora();
        let mut m = self.abrir();
        if m.len() + piezas.len() > MAXIMO {
            aligerar(&mut m, hora);
        }
        let claves: Vec<(i64, String)> = piezas.into_iter().map(|p| (proyecto, p)).collect();
        if let Some(c) = visto.and_then(|v| claves.iter().filter_map(|k| m.get(k)).filter(|c| c.persona != q.id && c.hora > v).max_by_key(|c| c.hora)) {
            return Err((c.nombre.clone(), hora - c.hora));
        }
        let antes = claves.into_iter().map(|k| { let c = m.insert(k.clone(), Cambio { hora, persona: q.id, nombre: q.nombre.clone() }); (k, c) }).collect();
        Ok(Apartado { hora, antes })
    }

    /// Lo que se cambió en varios documentos de una vez: a quien tenga abierta la ficha de uno se le dirá al guardarla.
    pub fn anotar(&self, proyecto: i64, q: &Persona, tocados: &[(i64, Vec<String>)]) {
        let v = tocados.iter().flat_map(|(id, campos)| piezas("/api/documentos/{id}", &format!("documentos/{id}"), Some(&campos.iter().map(|c| (c.clone(), Value::Null)).collect())));
        let _ = self.apartar(proyecto, v.collect(), q, None);
    }

    /// Si se aplicó, vale la hora en que terminó: quien leyó mientras tanto pudo ver lo de antes. Si no, todo como estaba.
    fn terminar(&self, a: Apartado, bien: bool) {
        let hora = self.hora();
        let mut m = self.abrir();
        for (k, antes) in a.antes {
            // otra persona guardó encima mientras tanto: manda lo suyo
            if m.get(&k).is_none_or(|c| c.hora != a.hora) {
                continue;
            }
            match (bien, antes) {
                (true, _) => { m.entry(k).and_modify(|c| c.hora = hora); }
                (false, Some(c)) => { m.insert(k, c); }
                (false, None) => { m.remove(&k); }
            }
        }
    }
}

/// Fuera lo que es más viejo que cualquier sesión y, si aún sobra, la mitad más antigua.
fn aligerar(m: &mut HashMap<(i64, String), Cambio>, ya: i64) {
    m.retain(|_, c| c.hora > ya - DURACION * 1000);
    if m.len() > MAXIMO / 2 {
        let mut v: Vec<i64> = m.values().map(|c| c.hora).collect();
        v.sort_unstable();
        let corte = v[v.len() / 2];
        m.retain(|_, c| c.hora > corte);
    }
}

fn aviso(quien: &str, hace: i64) -> String {
    let min = hace.max(0) / 60_000;
    let (t, n) = if min < 1 { (AVISOS[0], 0) } else if min < 60 { (AVISOS[1], min) } else { (AVISOS[2], min / 60) };
    t.replace("{n}", &n.to_string()).replace("{quien}", quien)
}

/// Deja pasar un cambio si nadie más tocó lo mismo desde que esta persona lo leyó. Si no, 409 y no se aplica nada.
pub(super) async fn guardar(req: Request, next: Next) -> Response {
    let x = req.extensions();
    let (Some(libro), Some(q), Some(ruta)) = (x.get::<Libro>().cloned(), x.get::<Quien>().cloned(), x.get::<MatchedPath>().map(|m| m.as_str().to_string())) else { return next.run(req).await };
    if *req.method() != Method::PUT || !compartida(&ruta) {
        return next.run(req).await;
    }
    let (partes, cuerpo) = req.into_parts();
    let Ok(cuerpo) = to_bytes(cuerpo, 8 << 20).await else { return malo("La petición es demasiado grande.").into_response() };
    let camino = match super::puerta::pedido(&partes).await {
        Ok(x) => x.0,
        Err(e) => return e.into_response(),
    };
    let piezas = piezas(&ruta, &camino, serde_json::from_slice(&cuerpo).ok().as_ref());
    let visto = partes.headers.get(VISTO).and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
    let apartado = match libro.choques.apartar(libro.proyecto, piezas, &q.persona, visto) {
        Ok(a) => a,
        Err((quien, hace)) => return (StatusCode::CONFLICT, Json(json!({"error": aviso(&quien, hace), "choque": true}))).into_response(),
    };
    let r = next.run(Request::from_parts(partes, Body::from(cuerpo))).await;
    libro.choques.terminar(apartado, r.status().is_success());
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(id: i64) -> Persona {
        Persona { id, nombre: format!("P{id}"), correo: String::new(), admin: false }
    }

    #[test]
    fn una_pieza_es_lo_que_se_cambia() {
        let de = |ruta: &str, camino: &str, v: Value| piezas(ruta, camino, Some(&v));
        let celda = |d: i64, c: &str, mas: Value| { let mut v = json!({"documento": d, "columna": c}); v.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone()); de("/api/matrices/{id}/celda", "/api/matrices/3/celda", v) };
        assert_eq!(celda(1, "n", json!({"valor": "a"})), celda(1, "n", json!({"confirmar": true})), "dar por buena una celda choca con cambiarla");
        assert_ne!(celda(1, "n", json!({"valor": "a"})), celda(2, "n", json!({"valor": "a"})));
        assert_ne!(celda(1, "n", json!({"valor": "a"})), celda(1, "m", json!({"valor": "a"})));
        let doc = |v: Value| de("/api/documentos/{id}", "/api/documentos/5", v);
        assert_ne!(doc(json!({"notas": "x"})), doc(json!({"favorito": true})));
        assert_eq!(doc(json!({"titulo": "x"})), doc(json!({"doi": "10.1/x"})), "la ficha es una sola pieza");
        assert_eq!(doc(json!({"titulo": "x", "notas": "y"})).len(), 2);
        // una tesis entera, un cuerpo vacío o uno que no es JSON: la dirección
        for v in [Some(json!({"titulo": "x", "texto": "y"})), Some(json!({})), Some(json!([1])), None] {
            assert_eq!(piezas("/api/tesis/{id}", "/api/tesis/2", v.as_ref()), ["/api/tesis/2"], "{v:?}");
        }
        let temas = |v: Vec<i64>| de("/api/mapa/temas/nombre", "/api/mapa/temas/nombre", json!({"documentos": v, "nombre": "x"}));
        assert_ne!(temas((0..900).collect()), temas((1..900).collect()));
        assert_eq!(temas((0..900).collect())[0].len(), 64);
        for r in ["/api/registros/{id}", "/api/registros/{id}/segundo", "/api/registros/{id}/pactado", "/api/registros/{id}/sesgo/{dominio}", "/api/escribir/decision"] {
            assert!(!compartida(r), "{r}");
        }
        // cada dirección de la lista existe
        let v = crate::auditoria::rutas_del_programa();
        assert!(PIEZAS.iter().all(|x| v.iter().any(|(m, r)| m == "PUT" && r == x.0)));
    }

    #[test]
    fn lo_que_no_se_aplica_no_cuenta() {
        let c = Choques::default();
        let k = || vec!["/api/tesis/2".to_string()];
        let leido = c.hora();
        let a = c.apartar(1, k(), &p(1), Some(leido)).unwrap();
        assert!(c.apartar(1, k(), &p(2), Some(leido)).is_err(), "mientras se aplica ya cuenta");
        assert!(c.apartar(2, k(), &p(2), Some(leido)).is_ok(), "en otro proyecto no");
        c.terminar(a, false);
        let b = c.apartar(1, k(), &p(2), Some(leido)).unwrap();
        // quien leyó mientras se guardaba pudo ver lo de antes
        let entre = c.hora();
        c.terminar(b, true);
        assert_eq!(c.apartar(1, k(), &p(1), Some(entre)).err().unwrap().0, "P2");
        // «siempre» (sin hora) pasa, y si quien iba delante termina después, manda lo último que se guardó
        let lento = c.apartar(1, k(), &p(2), None).unwrap();
        let encima = c.apartar(1, k(), &p(1), None).unwrap();
        c.terminar(encima, true);
        c.terminar(lento, false);
        assert_eq!(c.apartar(1, k(), &p(3), Some(leido)).err().unwrap().0, "P1");
        assert!(c.apartar(1, k(), &p(1), Some(leido)).is_ok(), "lo de una misma no choca");
    }

    #[test]
    fn la_memoria_tiene_un_limite() {
        let c = Choques::default();
        for i in 0..(MAXIMO + 10) {
            let a = c.apartar(1, vec![format!("/api/tesis/{i}")], &p(1), None).unwrap();
            c.terminar(a, true);
        }
        assert!(c.abrir().len() <= MAXIMO);
        assert!(c.apartar(1, vec![format!("/api/tesis/{}", MAXIMO + 9)], &p(2), Some(0)).is_err(), "se olvida lo más viejo, no lo último");
    }

    #[test]
    fn se_dice_quien_y_cuando() {
        assert_eq!(aviso("Ana", 20_000), "Ana lo cambió hace un momento, después de que abrieras esta página.");
        assert_eq!(aviso("Ana", 4 * 60_000), "Ana lo cambió hace 4 min, después de que abrieras esta página.");
        assert_eq!(aviso("Ana", 3 * 3_600_000 + 5), "Ana lo cambió hace 3 h, después de que abrieras esta página.");
    }
}
