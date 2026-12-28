//! Un servidor de equipos de prueba, con sus personas y sus proyectos.
#![allow(dead_code)]
use super::comun::*;
use axum::Router;
use rust_ragis::equipos::{servidor, Ajustes, Equipos};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const BASE: &str = "http://127.0.0.1:19990";
pub const CLAVE: &str = "cuatro palabras sin relación";

pub struct Banco {
    pub raiz: PathBuf,
    pub e: Arc<Equipos>,
    pub r: Router,
}

pub fn galleta(x: &Resp) -> String {
    x.cabeceras["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string()
}

impl Banco {
    /// Un servidor recién activado y la sesión de quien lo administra.
    pub async fn nuevo() -> (Banco, String) {
        let raiz = std::env::temp_dir().join(format!("rr-equipos-{}", rust_ragis::util::unico()));
        std::fs::create_dir_all(raiz.join("equipos")).unwrap();
        let a = Ajustes { ollama: servidor_falso(), modelo_chat: "chat:falso".into(), modelo_vectores: "vec:falso".into(), nombres: vec!["ragis.ejemplo.org".into()], ..Default::default() };
        std::fs::write(raiz.join("equipos/servidor.json"), serde_json::to_string(&a).unwrap()).unwrap();
        let e = Arc::new(Equipos::crear(&raiz).unwrap());
        let codigo = {
            let con = e.conexion().unwrap();
            let id = rust_ragis::equipos::personas::crear(&con, "Alba", "alba@ejemplo.org", true).unwrap();
            rust_ragis::equipos::personas::invitar(&con, id).unwrap()
        };
        let b = Banco { raiz, r: servidor::router(e.clone()), e };
        let s = b.aceptar(&codigo).await;
        (b, s)
    }

    pub async fn pide(&self, metodo: &str, ruta: &str, cuerpo: Option<Value>, sesion: &str) -> Resp {
        pedir(&self.r, metodo, &format!("{BASE}{ruta}"), cuerpo, Some(sesion).filter(|s| !s.is_empty())).await
    }

    pub async fn aceptar(&self, codigo: &str) -> String {
        let x = self.pide("POST", "/api/equipos/invitacion", Some(json!({"codigo": codigo, "clave": CLAVE})), "").await;
        assert_eq!(x.estado, 200, "{}", x.texto);
        galleta(&x)
    }

    pub async fn persona(&self, admin: &str, nombre: &str) -> (i64, String) {
        let x = self.pide("POST", "/api/equipos/personas", Some(json!({"nombre": nombre, "correo": format!("{}@ejemplo.org", nombre.to_lowercase())})), admin).await.json();
        (x["id"].as_i64().unwrap(), self.aceptar(x["invitacion"].as_str().unwrap()).await)
    }

    pub async fn proyecto(&self, admin: &str, nombre: &str, direccion: i64) -> i64 {
        let x = self.pide("POST", "/api/equipos/proyectos", Some(json!({"nombre": nombre, "direccion": direccion})), admin).await;
        assert_eq!(x.estado, 200, "{}", x.texto);
        x.json()["id"].as_i64().unwrap()
    }

    pub async fn anadir(&self, quien: &str, proyecto: i64, nombre: &str, rol: &str) -> Resp {
        self.pide("POST", &format!("/api/equipos/proyectos/{proyecto}/miembros"), Some(json!({"correo": format!("{}@ejemplo.org", nombre.to_lowercase()), "rol": rol})), quien).await
    }

    pub fn todo_lo_guardado(&self) -> Vec<u8> {
        fn lee(d: &Path, v: &mut Vec<u8>) {
            for f in std::fs::read_dir(d).unwrap().flatten() {
                if f.path().is_dir() { lee(&f.path(), v) } else { v.extend(std::fs::read(f.path()).unwrap_or_default()) }
            }
        }
        let mut v = vec![];
        lee(&self.raiz.join("equipos"), &mut v);
        v
    }
}
