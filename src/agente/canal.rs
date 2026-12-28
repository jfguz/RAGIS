//! A quién se le va contando cómo va la respuesta. Sin nadie escuchando (la API de una vez, el MCP) no se cuenta nada.
use serde_json::{json, Value};
use tokio::sync::mpsc;

#[derive(Default)]
pub struct Canal(pub Option<mpsc::Sender<(&'static str, Value)>>);

impl Canal {
    /// Falso si quien escuchaba se fue: hay que dejar de trabajar.
    pub async fn decir(&self, nombre: &'static str, datos: Value) -> bool {
        match &self.0 {
            Some(tx) => tx.send((nombre, datos)).await.is_ok(),
            None => true,
        }
    }

    /// Qué está haciendo ahora con esa parte: «buscar», «leer», «redactar», «comprobar» o «fuera» (en las bases de literatura). Se dice cuando de verdad empieza.
    pub async fn fase(&self, cual: &str, parte: usize, vuelta: usize) -> bool {
        self.decir("fase", json!({"fase": cual, "parte": parte, "vuelta": vuelta})).await
    }
}
