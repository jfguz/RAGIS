//! Tareas en segundo plano con progreso visible y cancelación.
use crate::util::ahora;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Quién pide algo en un servidor compartido. En el modo personal no hay nadie: todo es de la misma persona.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Pide {
    pub persona: i64,
    /// Puede ver los datos del estudio.
    pub datos: bool,
    /// Lleva los ajustes del proyecto.
    pub ajustes: bool,
}

tokio::task_local! { static PIDE: Pide }
tokio::task_local! { static EN_MARCHA: Arc<Tarea> }

/// Por dónde pasan las tareas que se dividen en fases.
pub const TODAS: &[&str] = &["buscar", "leer", "redactar", "comprobar"];
pub const EXTRAER: &[&str] = &["buscar", "leer", "comprobar"];
pub const IDEAS: &[&str] = &["leer", "comprobar"];
pub const PROPONER: &[&str] = &["buscar", "leer"];

/// Qué está haciendo de verdad la tarea en la que se llama: «buscar», «leer», «redactar» o «comprobar». Lo dice el código que lo
/// hace, no un reloj. Fuera de una tarea no hace nada.
pub fn fase(cual: &'static str) {
    let _ = EN_MARCHA.try_with(|t| {
        if let Ok(mut e) = t.estado.lock() {
            e.fase = cual;
        }
    });
}

/// Atiende una petición sabiendo de quién es.
pub async fn a_nombre_de<F: std::future::Future>(quien: Pide, f: F) -> F::Output {
    PIDE.scope(quien, f).await
}

/// Espera a `f`, salvo que pidan parar: lo que tarda es el modelo, y no hay que aguardar a que acabe para hacer caso.
pub async fn salvo_que<T>(parar: &impl Fn() -> bool, f: impl std::future::Future<Output = T>) -> Option<T> {
    let mut f = std::pin::pin!(f);
    loop {
        tokio::select! {
            r = &mut f => return Some(r),
            _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => if parar() { return None },
        }
    }
}

/// Lo que está en marcha, apuntado en disco: si el programa se cierra a mitad, al volver se dice qué se cortó.
#[derive(Default)]
struct Apunte {
    ruta: Option<PathBuf>,
    en_marcha: Mutex<BTreeMap<u64, Cortada>>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Cortada {
    nombre: String,
    inicio: i64,
    de: Option<Pide>,
}

impl Apunte {
    fn cambia(&self, f: impl FnOnce(&mut BTreeMap<u64, Cortada>)) {
        let Some(ruta) = &self.ruta else { return };
        let mut v = self.en_marcha.lock().unwrap_or_else(|x| x.into_inner());
        f(&mut v);
        // sin apunte se trabaja igual: solo se pierde el aviso
        if v.is_empty() {
            let _ = std::fs::remove_file(ruta);
        } else if std::fs::write(ruta, serde_json::to_vec(&v.values().collect::<Vec<_>>()).unwrap_or_default()).is_ok() {
            crate::util::solo_dueno(ruta, 0o600);
        }
    }
}

pub struct Tarea {
    pub id: u64,
    pub nombre: String,
    de: Option<Pide>,
    cancelar: AtomicBool,
    estado: Mutex<Estado>,
    /// Por dónde pasa, en orden. Vacío: no se divide en fases.
    fases: std::sync::OnceLock<&'static [&'static str]>,
    apunte: Arc<Apunte>,
}

struct Estado {
    estado: &'static str,
    progreso: f64,
    mensaje: String,
    inicio: i64,
    fin: Option<i64>,
    resultado: Value,
    fase: &'static str,
}

impl Tarea {
    /// El trabajo de esta tarea, que irá diciendo su `fase`.
    pub async fn con_fases<F: std::future::Future>(self: Arc<Self>, fases: &'static [&'static str], trabajo: F) -> F::Output {
        let _ = self.fases.set(fases);
        EN_MARCHA.scope(self, trabajo).await
    }

    pub fn avanzar(&self, hechos: usize, total: usize, mensaje: impl Into<String>) {
        if let Ok(mut e) = self.estado.lock() {
            e.progreso = if total == 0 { 0.0 } else { (hechos as f64 / total as f64 * 100.0).min(99.0) };
            e.mensaje = mensaje.into();
        }
    }

    pub fn terminar(&self, resultado: Value, mensaje: impl Into<String>) {
        if let Ok(mut e) = self.estado.lock() {
            let parada = self.cancelada();
            e.estado = if parada { "cancelada" } else { "terminada" };
            e.progreso = 100.0;
            e.mensaje = match mensaje.into() {
                // «Informe listo» no es verdad si se paró a mitad
                m if parada && !m.starts_with("En pausa") => if m.contains(|c: char| c.is_ascii_digit()) { format!("Se paró antes de acabar: {m}") } else { "Se paró antes de acabar.".into() },
                m => m,
            };
            e.resultado = resultado;
            e.fin = Some(ahora());
        }
        self.apunte.cambia(|v| drop(v.remove(&self.id)));
    }

    pub fn fallar(&self, error: impl Into<String>) {
        if let Ok(mut e) = self.estado.lock() {
            e.estado = if self.cancelada() { "cancelada" } else { "error" };
            e.mensaje = error.into();
            e.fin = Some(ahora());
        }
        self.apunte.cambia(|v| drop(v.remove(&self.id)));
    }

    pub fn cancelada(&self) -> bool {
        self.cancelar.load(Ordering::Relaxed)
    }

    pub fn json(&self) -> Value {
        let e = self.estado.lock().unwrap_or_else(|x| x.into_inner());
        json!({"id": self.id, "nombre": self.nombre, "estado": e.estado, "progreso": e.progreso.round(), "mensaje": e.mensaje,
               "inicio": e.inicio, "fin": e.fin, "resultado": e.resultado, "fases": self.fases.get().copied().unwrap_or_default(), "fase": e.fase,
               "segundos": e.fin.unwrap_or_else(ahora) - e.inicio})
    }

    /// Lo que ve quien pregunta. Una tarea puede llevar lo que dijo un participante (en su nombre, su avance o su
    /// resultado): sin «Datos del estudio» solo se ve entera la que empezó alguien que tampoco lo tiene.
    fn json_para(&self, quien: Option<Pide>) -> Value {
        let mut v = self.json();
        let Some(q) = quien else { return v };
        if !q.datos && self.de.is_none_or(|d| d.datos) {
            (v["nombre"], v["mensaje"], v["resultado"]) = (json!("Tarea de otra persona"), json!(""), Value::Null);
        }
        v["parar"] = json!(self.la_para(q));
        v
    }

    fn la_para(&self, q: Pide) -> bool {
        q.ajustes || self.de.is_some_and(|d| d.persona == q.persona)
    }

    fn en_curso(&self) -> bool {
        self.estado.lock().map(|e| e.estado == "en curso").unwrap_or(false)
    }
}

#[derive(Default)]
pub struct Tareas {
    lista: Mutex<VecDeque<Arc<Tarea>>>,
    siguiente: AtomicU64,
    apunte: Arc<Apunte>,
}

impl Tareas {
    /// Con el apunte en `ruta`. Lo que quedó en él es lo que se cortó la última vez.
    pub fn con_apunte(ruta: PathBuf) -> Tareas {
        let cortadas: Vec<Cortada> = std::fs::read(&ruta).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let _ = std::fs::remove_file(&ruta);
        let ts = Tareas { apunte: Arc::new(Apunte { ruta: Some(ruta), ..Default::default() }), ..Default::default() };
        for c in cortadas {
            let id = ts.siguiente.fetch_add(1, Ordering::Relaxed) + 1;
            let mensaje = "Se cortó al cerrarse RAGIS. Lo que ya estaba guardado sigue ahí; para terminar, vuelve a empezarla.".into();
            let estado = Mutex::new(Estado { estado: "error", progreso: 0.0, mensaje, inicio: c.inicio, fin: Some(ahora()), resultado: Value::Null, fase: "" });
            let t = Tarea { id, nombre: c.nombre, de: c.de, cancelar: AtomicBool::new(false), estado, fases: Default::default(), apunte: ts.apunte.clone() };
            ts.lista.lock().unwrap_or_else(|x| x.into_inner()).push_front(Arc::new(t));
        }
        ts
    }

    pub fn nueva(&self, nombre: impl Into<String>) -> Arc<Tarea> {
        let t = Arc::new(Tarea {
            apunte: self.apunte.clone(),
            id: self.siguiente.fetch_add(1, Ordering::Relaxed) + 1,
            nombre: nombre.into(),
            de: PIDE.try_with(|q| *q).ok(),
            cancelar: AtomicBool::new(false),
            fases: Default::default(),
            estado: Mutex::new(Estado { estado: "en curso", progreso: 0.0, mensaje: "Empezando…".into(), inicio: ahora(), fin: None, resultado: Value::Null, fase: "" }),
        });
        self.apunte.cambia(|v| drop(v.insert(t.id, Cortada { nombre: t.nombre.clone(), inicio: ahora(), de: t.de })));
        let mut l = self.lista.lock().unwrap_or_else(|x| x.into_inner());
        l.push_front(t.clone());
        // se guardan las 40 últimas (las que siguen en curso no se descartan)
        while l.len() > 40 {
            match l.iter().rposition(|x| !x.en_curso()) {
                Some(i) => {
                    l.remove(i);
                }
                None => break,
            }
        }
        t
    }

    /// Una tarea «en curso» que ya no tiene quien la haga (se paró sin decirlo, o falló de golpe) no va a acabar nunca.
    fn cerrar_abandonadas(&self) {
        let Ok(l) = self.lista.lock() else { return };
        for t in l.iter().filter(|t| Arc::strong_count(t) == 1 && t.en_curso()) {
            t.fallar(if t.cancelada() { "Se paró antes de acabar." } else { "Se cortó por un fallo. Lo que ya estaba guardado sigue ahí; para terminar, vuelve a empezarla." });
        }
    }

    pub fn listar(&self) -> Vec<Value> {
        self.cerrar_abandonadas();
        let quien = PIDE.try_with(|q| *q).ok();
        self.lista.lock().map(|l| l.iter().map(|t| t.json_para(quien)).collect()).unwrap_or_default()
    }

    /// ¿Puede pararla quien lo pide? Nada si no existe.
    pub fn se_puede_parar(&self, id: u64) -> Option<bool> {
        let quien = PIDE.try_with(|q| *q).ok();
        self.lista.lock().ok()?.iter().find(|t| t.id == id).map(|t| quien.is_none_or(|q| t.la_para(q)))
    }

    pub fn cancelar(&self, id: u64) -> bool {
        self.lista
            .lock()
            .ok()
            .and_then(|l| l.iter().find(|t| t.id == id).cloned())
            .map(|t| {
                t.cancelar.store(true, Ordering::Relaxed);
                true
            })
            .unwrap_or(false)
    }

    pub fn activas(&self) -> usize {
        self.cerrar_abandonadas();
        self.lista.lock().map(|l| l.iter().filter(|t| t.en_curso()).count()).unwrap_or(0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_que_nadie_hace_no_sigue_en_curso() {
        let ts = Tareas::default();
        let (a, b, c) = (ts.nueva("Falla de golpe"), ts.nueva("Se para sin decirlo"), ts.nueva("Sigue"));
        ts.cancelar(b.id);
        assert_eq!(ts.activas(), 3);
        drop((a, b));
        assert_eq!(ts.activas(), 1);
        let v = ts.listar();
        assert_eq!(v.iter().map(|t| t["estado"].as_str().unwrap_or("")).collect::<Vec<_>>(), ["en curso", "cancelada", "error"]);
        c.terminar(Value::Null, "Listo");
        assert_eq!(ts.listar()[0]["estado"], "terminada");
    }

    #[tokio::test]
    async fn la_fase_la_dice_quien_la_hace() {
        let ts = Tareas::default();
        let t = ts.nueva("Preguntar a fondo");
        fase("leer"); // fuera de una tarea no hace nada
        assert_eq!((&t.json()["fases"], &t.json()["fase"]), (&json!([]), &json!("")));
        t.clone()
            .con_fases(TODAS, async {
                fase("leer");
                assert_eq!(ts.listar()[0]["fase"], "leer");
                fase("redactar");
            })
            .await;
        assert_eq!((&t.json()["fases"], &t.json()["fase"]), (&json!(TODAS), &json!("redactar")));
    }

    #[test]
    fn ciclo_de_una_tarea() {
        let ts = Tareas::default();
        let t = ts.nueva("Importar");
        t.avanzar(1, 4, "1 de 4");
        assert_eq!(t.json()["progreso"], 25.0);
        assert_eq!(ts.activas(), 1);
        assert!(ts.cancelar(t.id));
        t.terminar(json!({"n": 1}), "listo");
        assert_eq!((&t.json()["estado"], &t.json()["mensaje"]), (&json!("cancelada"), &json!("Se paró antes de acabar.")));
        assert_eq!(ts.activas(), 0);
        for i in 0..50 {
            ts.nueva(format!("t{i}")).terminar(Value::Null, "");
        }
        assert_eq!(ts.listar().len(), 40);
    }

    #[test]
    fn lo_que_corta_un_reinicio_se_dice_una_vez() {
        let ruta = std::env::temp_dir().join(format!("rr-tareas-{}.json", crate::util::unico()));
        let ts = Tareas::con_apunte(ruta.clone());
        let (a, _b) = (ts.nueva("Leer «cap1.docx»"), ts.nueva("Buscar en Crossref"));
        a.terminar(Value::Null, "Informe listo");
        drop(ts); // se va la luz
        let ts = Tareas::con_apunte(ruta.clone());
        let l = ts.listar();
        assert_eq!((l.len(), &l[0]["nombre"], &l[0]["estado"]), (1, &json!("Buscar en Crossref"), &json!("error")));
        assert!(l[0]["mensaje"].as_str().unwrap().starts_with("Se cortó al cerrarse RAGIS"));
        assert!(Tareas::con_apunte(ruta.clone()).listar().is_empty() && !ruta.exists());
    }

    #[tokio::test]
    async fn parar_no_espera_al_modelo() {
        let antes = std::time::Instant::now();
        assert!(salvo_que(&|| true, tokio::time::sleep(std::time::Duration::from_secs(30))).await.is_none());
        assert!(antes.elapsed().as_secs() < 5);
        assert_eq!(salvo_que(&|| true, async { 7 }).await, Some(7), "lo que ya está se aprovecha");
    }
}
