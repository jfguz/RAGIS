//! Datos propios: entrevistas, diarios y notas de campo. Se guardan solo como texto y aparte de la literatura, y antes
//! se pueden quitar los nombres y demás datos personales. Todo ocurre en este equipo.
use super::sitio::{self, Paso};
use crate::config::Config;
use crate::entrevistas::tiempos::{self, Marca, Tiempos};
use crate::estado::App;
use crate::util::{ahora, malo, sha256, Res};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, LazyLock};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Cambio {
    pub texto: String,
    pub por: String,
    /// persona | lugar | centro | correo | telefono | documento | enlace | fecha
    #[serde(default)]
    pub tipo: String,
    #[serde(default)]
    pub veces: usize,
}

const ETIQUETAS: &[(&str, &str)] = &[("persona", "Persona"), ("lugar", "Lugar"), ("centro", "Centro"), ("correo", "Correo"), ("telefono", "Teléfono"), ("documento", "Documento"), ("enlace", "Enlace"), ("fecha", "Fecha")];

/// Dónde sale una palabra o expresión entera, sin contar si va dentro de otra.
pub(super) fn veces(texto: &str, x: &str) -> Vec<(usize, usize)> {
    let letra = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    texto.match_indices(x).filter(|(i, _)| !letra(texto[..*i].chars().next_back()) && !letra(texto[i + x.len()..].chars().next())).map(|(i, _)| (i, i + x.len())).collect()
}

/// Lo que tiene una forma reconocible: correos, teléfonos, documentos, enlaces y fechas completas.
pub fn por_forma(texto: &str) -> Vec<(String, &'static str)> {
    static F: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
        [
            ("correo", r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}"),
            ("enlace", r"(?:https?://|www\.)[^\s)>\]]+|(?:^|\s)@[A-Za-z0-9_.]{3,30}\b"),
            ("documento", r"(?i)\b(?:dni|c\.?\s?i\.?|c[ée]dula|pasaporte|ruc|cuil|cuit|nie|curp|rut|historia cl[ií]nica)\s*(?:n[.ºo°]*\s*)?:?\s*([A-Z]?\d[\d.\-/ ]{4,14}[\dA-Z])"),
            ("fecha", r"(?i)\b\d{1,2}\s+de\s+(?:enero|febrero|marzo|abril|mayo|junio|julio|agosto|sep?tiembre|octubre|noviembre|diciembre)(?:\s+del?\s+\d{4})?|\b\d{1,2}[/-]\d{1,2}[/-](?:19|20)?\d{2}\b"),
            ("telefono", r"(?:\+|\b)\d{1,3}[\s.-]?\(?\d{2,4}\)?(?:[\s.-]?\d{2,4}){2,3}\b"),
        ]
        .map(|(t, r)| (t, Regex::new(r).unwrap()))
        .into()
    });
    let mut v: Vec<(String, &'static str)> = vec![];
    for (tipo, r) in F.iter() {
        for m in r.captures_iter(texto) {
            let x = m.get(1).or(m.get(0)).unwrap().as_str().trim();
            if (*tipo != "telefono" || x.chars().filter(char::is_ascii_digit).count() >= 8) && !v.iter().any(|(y, _)| y.contains(x)) {
                v.push((x.to_string(), tipo));
            }
        }
    }
    v
}

/// Junta lo encontrado: cuenta cuántas veces sale, quita lo que no está en el texto y da a cada cosa su sustituto.
/// «Carmen Soto», «Carmen» y «Soto» son la misma persona.
pub fn proponer(texto: &str, hallado: Vec<(String, String)>) -> Vec<Cambio> {
    let mut v: Vec<Cambio> = vec![];
    let mut vistos = HashSet::new();
    let mut hallado: Vec<(String, String)> = hallado.into_iter().map(|(x, t)| (x.split_whitespace().collect::<Vec<_>>().join(" "), t)).collect();
    // un nombre completo también delata si solo sale el nombre o el apellido
    let partes: Vec<(String, String)> = hallado
        .iter()
        .filter(|(_, t)| t == "persona")
        .flat_map(|(x, _)| x.split(' ').filter(|p| p.chars().count() > 2 && p.starts_with(char::is_uppercase)).map(|p| (p.to_string(), "persona".to_string())).collect::<Vec<_>>())
        .collect();
    hallado.extend(partes);
    // y en las etiquetas de quien habla suele ir en mayúsculas o sin tilde
    let otras: Vec<(String, String)> = hallado.iter().filter(|(x, t)| t == "persona" && !x.contains(' ')).flat_map(|(x, _)| super::nombres::escrito_tambien(texto, x)).map(|x| (x, "persona".into())).collect();
    hallado.extend(otras);
    hallado.sort_by_key(|(x, _)| std::cmp::Reverse(x.chars().count()));
    let mut cuenta: BTreeMap<String, usize> = BTreeMap::new();
    for (x, tipo) in hallado {
        let Some((_, etiqueta)) = ETIQUETAS.iter().find(|e| e.0 == tipo) else { continue };
        let n = veces(texto, &x).len();
        // «comedor» o «la playa» no señalan a nadie: un nombre lleva mayúscula, cifra o arroba
        if !x.contains(|c: char| c.is_uppercase() || c.is_ascii_digit() || c == '@') {
            continue;
        }
        if n == 0 || x.chars().count() < 2 || !vistos.insert(x.clone()) {
            continue;
        }
        let mismo = v.iter().find(|c: &&Cambio| c.tipo == tipo && tipo == "persona" && c.texto.split(' ').any(|p| crate::texto::normalizar(p) == crate::texto::normalizar(&x))).map(|c| c.por.clone());
        let por = mismo.unwrap_or_else(|| {
            let k = cuenta.entry(tipo.clone()).or_default();
            *k += 1;
            format!("[{etiqueta} {k}]")
        });
        v.push(Cambio { texto: x, por, tipo, veces: n });
    }
    v
}

/// Dónde va cada sustituto, en orden: primero las expresiones más largas, y sin tocar trozos de otras palabras.
fn hechos<'a>(texto: &str, cambios: &'a [Cambio]) -> Vec<(usize, usize, &'a str)> {
    let mut orden: Vec<&Cambio> = cambios.iter().filter(|c| !c.texto.trim().is_empty()).collect();
    orden.sort_by_key(|c| std::cmp::Reverse(c.texto.chars().count()));
    let mut hechos: Vec<(usize, usize, &str)> = vec![];
    for c in orden {
        for (a, b) in veces(texto, &c.texto) {
            if !hechos.iter().any(|(x, y, _)| a < *y && *x < b) {
                hechos.push((a, b, &c.por));
            }
        }
    }
    hechos.sort();
    hechos
}

/// Cambia cada expresión por su sustituto.
pub fn aplicar(texto: &str, cambios: &[Cambio]) -> String {
    let (mut s, mut i) = (String::with_capacity(texto.len()), 0);
    for (a, b, por) in hechos(texto, cambios) {
        s.push_str(&texto[i..a]);
        s.push_str(por);
        i = b;
    }
    s.push_str(&texto[i..]);
    s
}

const PIDE: &str = "Eres un ayudante que protege la identidad de las personas entrevistadas. Del fragmento de una transcripción, copia tal cual aparecen los nombres de personas (también apodos), los lugares concretos (barrios, pueblos, ciudades, calles) y los centros (hospitales, empresas, colegios, iglesias, asociaciones). No incluyas países, idiomas, meses, palabras corrientes ni a personas públicas o autores citados. Si no hay nada, devuelve la lista vacía.";

/// Lo que habría que cambiar: por su forma siempre, y con el modelo local si está disponible (`true` si ayudó).
pub async fn buscar(app: &Arc<App>, texto: &str, tarea: &crate::tareas::Tarea) -> (Vec<Cambio>, bool) {
    let mut hallado: Vec<(String, String)> = por_forma(texto).into_iter().map(|(x, t)| (x, t.to_string())).collect();
    let forma = serde_json::json!({"type": "object", "properties": {"datos": {"type": "array", "items": {"type": "object", "properties": {
        "texto": {"type": "string"}, "tipo": {"type": "string", "enum": ["persona", "lugar", "centro"]}}, "required": ["texto", "tipo"]}}}, "required": ["datos"]});
    let mut con_ia = false;
    // aquí el texto aún lleva los nombres: solo lo lee un modelo de este equipo, esté elegido el que esté, y no queda copia
    let mut cfg = app.cfg();
    if cfg.destino().0.externo {
        cfg = Config { ia_proveedor: "ollama".into(), ..cfg };
    }
    let ia = app.ia_con(&cfg, "Señalar datos personales en datos propios antes de guardarlos").sin_textos(true);
    let partes = if cfg.destino().0.externo { vec![] } else { trozos(texto, 2500) };
    for (i, t) in partes.iter().enumerate() {
        if tarea.cancelada() {
            break;
        }
        tarea.avanzar(i, partes.len(), format!("Parte {} de {}", i + 1, partes.len()));
        match ia.json_con_forma(PIDE, t, 700, forma.clone()).await {
            Ok(v) => {
                con_ia = true;
                for d in v["datos"].as_array().into_iter().flatten() {
                    hallado.push((d["texto"].as_str().unwrap_or("").to_string(), d["tipo"].as_str().unwrap_or("").to_string()));
                }
            }
            Err(_) => break,
        }
    }
    // lo que la IA no haya dicho se propone igualmente: es mejor mirar de más
    let dichos: HashSet<String> = hallado.iter().flat_map(|(x, _)| x.split_whitespace().map(String::from).collect::<Vec<_>>()).collect();
    hallado.extend(super::nombres::por_su_forma(texto).into_iter().filter(|(n, _)| !n.split(' ').all(|p| dichos.contains(p) || p.starts_with(char::is_lowercase))).map(|(n, t)| (n, t.to_string())));
    if con_ia {
        crate::usos::anotar(app, "Señalar datos personales en datos propios antes de guardarlos", "").await;
    }
    (proponer(texto, hallado), con_ia)
}

/// Trozos de una transcripción: párrafos enteros, sin perder ninguna línea.
pub(super) fn trozos(texto: &str, maximo: usize) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for p in texto.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
        match v.last_mut() {
            Some(u) if u.chars().count() + p.chars().count() < maximo => {
                u.push('\n');
                u.push_str(p);
            }
            _ => v.push(p.to_string()),
        }
    }
    v
}

/// Guarda un dato propio. No se busca su DOI ni se consulta nada fuera, y no guarda el archivo del que salió.
pub fn guardar(con: &mut Connection, titulo: &str, texto: &str, etiquetas: &str) -> Res<i64> {
    let tx = con.transaction()?;
    let id = guardar_en(&tx, titulo, texto, etiquetas)?;
    tx.commit()?;
    Ok(id)
}

/// Lo mismo, con el minuto de cada frase. `de`: el texto como se leyó del archivo, que la persona puede haber retocado antes de guardar.
pub fn guardar_con_tiempos(con: &Connection, (titulo, texto, etiquetas): (&str, &str, &str), cambios: &[Cambio], de: &Tiempos) -> Res<i64> {
    let texto = texto.replace("\r\n", "\n");
    let mut marcas = de.marcas.clone();
    if marcas.iter().any(|m| m.desde > m.hasta) || marcas.last().is_some_and(|m| m.hasta > de.texto.chars().count()) {
        return Err(malo("Los tiempos no son de ese texto."));
    }
    if texto != de.texto {
        let mudados = super::corregir::mudar(&de.texto, &texto, &marcas.iter().map(|m| (m.desde, m.hasta)).collect::<Vec<_>>())
            .ok_or_else(|| malo("Has cambiado tantas palabras que ya no se sabe el minuto de cada frase. Guárdala sin tiempos, o trae el archivo otra vez y corrígela después de guardarla."))?;
        marcas = marcas.into_iter().zip(mudados).filter_map(|(m, s)| s.map(|(desde, hasta)| Marca { desde, hasta, ..m })).collect();
        tiempos::con_voces(&texto.chars().collect::<Vec<_>>(), &mut marcas);
    }
    let marcas = tiempos::tras_cambios(&texto, &hechos(&texto, cambios), &marcas);
    let texto = aplicar(&texto, cambios);
    let id = guardar_en(con, titulo, &texto, etiquetas)?;
    let paso = Paso::nuevo(&texto, &sitio::Texto::de(con, id)?);
    let marcas: Vec<Marca> = marcas.into_iter().filter_map(|m| paso.de((m.desde, m.hasta)).map(|(desde, hasta)| Marca { desde, hasta, ..m })).collect();
    tiempos::poner(con, id, &marcas)?;
    Ok(id)
}

/// Guardar, dentro de algo más grande que se guarda entero o no se guarda.
pub(super) fn guardar_en(con: &Connection, titulo: &str, texto: &str, etiquetas: &str) -> Res<i64> {
    let (titulo, texto) = (titulo.trim(), texto.replace("\r\n", "\n"));
    let v = trozos(&texto, 900);
    if titulo.is_empty() || v.is_empty() {
        return Err(malo("Hacen falta un título y algo de texto."));
    }
    let hash = sha256(texto.as_bytes());
    if let Some(t) = con.query_row("SELECT titulo FROM documentos WHERE hash=?", [&hash], |r| r.get::<_, String>(0)).optional()? {
        return Err(malo(format!("Ese texto ya está guardado como «{t}».")));
    }
    con.execute(
        "INSERT INTO documentos(tipo, titulo, etiquetas, archivo, hash, origen, caracteres, creado, modificado, lector, propio, meta_estado) VALUES ('texto',?,?,'',?,'propio',?,?,?,?,1,'propio')",
        params![titulo, crate::biblioteca::normalizar_etiquetas(etiquetas), hash, texto.chars().count() as i64, ahora(), ahora(), crate::pdf::LECTOR],
    )?;
    let id = con.last_insert_rowid();
    for (i, t) in v.iter().enumerate() {
        con.execute("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto) VALUES (?,?,NULL,'',?)", params![id, i as i64, t])?;
    }
    Ok(id)
}
