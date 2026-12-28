//! Una pregunta de referencia, contestada como en la pantalla y sin guardarla: de una vez (Rápida) o con el ciclo entero (Agente).
use super::Opciones;
use crate::agente;
use crate::estado::App;
use crate::ia::Ia;
use crate::preguntar::{self, Frase};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

pub struct Contestada {
    pub respuesta: String,
    pub borrador: String,
    pub frases: Vec<Frase>,
    /// (número del pasaje, su texto), en el orden de las citas.
    pub fuentes: Vec<(i64, String)>,
    pub parecido: Option<f32>,
    pub idioma: &'static str,
    pub tiempos: Value,
    pub reintentos: u32,
    pub detalle: Value,
}

fn cs(s: f64) -> f64 {
    (s * 100.0).round() / 100.0
}

pub async fn con_agente(app: &Arc<App>, ia: &Ia, pregunta: &str) -> Result<Contestada, String> {
    let pedido = agente::Pedido { pregunta: pregunta.into(), agente: true, ..Default::default() };
    let h = agente::contestar(app, ia, &pedido, &agente::canal::Canal(None)).await.map_err(|e| e.1)?.ok_or("Se canceló.")?;
    let m = &h.marcha;
    if let Some(e) = &m.sin_juez {
        return Err(e.clone());
    }
    Ok(Contestada {
        borrador: h.respuesta.clone(),
        respuesta: h.respuesta,
        fuentes: h.fuentes.iter().map(|e| (e.pasaje.id, e.pasaje.texto.clone())).collect(),
        frases: h.frases,
        parecido: h.parecido,
        idioma: preguntar::idioma(pregunta),
        tiempos: json!({"busqueda_s": cs(m.busqueda_s), "carga_s": m.metricas.carga_s, "lectura_s": m.metricas.lectura_s, "redaccion_s": m.metricas.redaccion_s, "tokens": m.metricas.tokens, "verificacion_s": cs(m.verificacion_s)}),
        reintentos: m.reintentos,
        detalle: h.detalle.unwrap_or(Value::Null),
    })
}

pub async fn rapida(app: &Arc<App>, ia: &Ia, op: &Opciones, pregunta: &str) -> Result<Contestada, String> {
    let t1 = Instant::now();
    let mut ctx = preguntar::preparar(app, pregunta, None).await.map_err(|e| e.1)?;
    let busqueda_s = t1.elapsed().as_secs_f64();
    let (mut tiempos, mut reintentos) = (Value::Null, 0);
    let borrador = if ctx.fuentes.is_empty() {
        preguntar::sin_pasajes(ctx.idioma).to_string()
    } else {
        // un fallo de Ollama (memoria, tiempo de espera) no tira la evaluación: se reintenta una vez y, si
        // vuelve a fallar, la pregunta cuenta como fallida (corrección 0) y se sigue con la siguiente
        let sistema = op.sistema.clone().unwrap_or_else(|| preguntar::sistema(ctx.idioma));
        let (t, m, n) = ia.responder_reintentando(&sistema, &ctx.mensaje, 3, |i, e| eprintln!("  AVISO: intento {i}: {e}; se reintenta")).await?;
        tiempos = json!({"busqueda_s": cs(busqueda_s), "carga_s": m.carga_s, "lectura_s": m.lectura_s, "redaccion_s": m.redaccion_s, "tokens": m.tokens});
        reintentos = n;
        t
    };
    let t_ver = Instant::now();
    let mut frases = if op.sin_juez || ctx.fuentes.is_empty() { preguntar::frases(&borrador, ctx.fuentes.len()) } else { preguntar::verificar(ia, &borrador, &ctx.piezas(), |_, _| {}).await? };
    if !op.sin_juez && !ctx.fuentes.is_empty() {
        preguntar::segunda::terminar(app, ia, pregunta, &mut ctx, &mut frases).await.map_err(|e| e.1)?;
    }
    if tiempos.is_object() {
        tiempos["verificacion_s"] = json!(cs(t_ver.elapsed().as_secs_f64()));
    }
    Ok(Contestada {
        respuesta: if ctx.fuentes.is_empty() { borrador.clone() } else { preguntar::montar(&frases) },
        borrador,
        frases,
        fuentes: ctx.fuentes.iter().map(|e| (e.pasaje.id, e.pasaje.texto.clone())).collect(),
        parecido: ctx.parecido,
        idioma: ctx.idioma,
        tiempos,
        reintentos,
        detalle: Value::Null,
    })
}
