//! Lo que el panel de Word pide a RAGIS: el código de una cita nueva y cómo se escriben todas. El documento lo cambia el
//! panel, campo a campo, desde dentro de Word; aquí solo entran y salen los campos.
use super::escribir::{huella, partir, poner_al_dia, LISTA};
use super::{campos, codigo, identificador, paquete, Biblioteca, Obras, Obra};
use crate::citar::{self, lector::Una};
use crate::estilos::{self, Estilo, Trozo};
use crate::formatos::{self, Referencia};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

/// Una obra que se va a citar: su clave en la biblioteca y cómo.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pedida {
    pub clave: String,
    pub pagina: String,
    /// «page», «chapter»… Vacío, página.
    pub parte: String,
    pub antes: String,
    pub despues: String,
}

/// Un campo del documento, en el orden en que se lee.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Leido {
    pub codigo: String,
    pub texto: String,
}

/// Un marcador oculto con el nombre de «Soto (2020)».
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Marca {
    pub nombre: String,
    pub texto: String,
}

fn marca(id: &str, nombre: &str) -> String {
    format!("{}n_{id}_{}", campos::MARCA, huella(nombre))
}

/// El código del campo de una cita nueva. Con `en_la_frase`, además el marcador del nombre, que va delante y fuera.
pub fn nueva(v: &[Pedida], en_la_frase: bool, solo_anio: bool, refs: &[Referencia]) -> Result<Value, String> {
    if v.is_empty() || (en_la_frase && v.len() > 1) {
        return Err("Elige una obra. Dentro de la frase solo se cita una cada vez.".into());
    }
    let mut obras = vec![];
    for p in v {
        let r = refs.iter().find(|r| !p.clave.is_empty() && r.clave == p.clave).ok_or_else(|| format!("«{}» no está en tu biblioteca.", p.clave))?;
        let una = Una {
            clave: p.clave.clone(),
            antes: p.antes.trim().into(),
            parte: (!p.pagina.trim().is_empty()).then(|| (codigo::parte(if p.parte.is_empty() { "page" } else { &p.parte }), p.pagina.trim().replace('–', "-"))),
            despues: p.despues.trim().into(),
            en_la_frase,
            solo_anio,
        };
        obras.push((r, una));
    }
    let id = identificador(&crate::util::unico());
    let mut v = codigo::nueva(&id, &obras.iter().map(|(r, u)| (*r, u)).collect::<Vec<_>>());
    // sin lo que se lee: así se sabe que está recién puesta (en MLA, «Soto (2020)» puede quedar vacía)
    v["properties"] = json!({});
    let nombre = if en_la_frase { format!("{} ", citar::en_la_frase(obras[0].0, "es")) } else { String::new() };
    Ok(json!({"codigo": codigo::escribir(codigo::DELANTE, &v), "nombre": nombre, "marca": if en_la_frase { marca(&id, &nombre) } else { String::new() }}))
}

fn trozos(v: &[Trozo]) -> Value {
    v.iter().filter(|t| !t.texto.is_empty()).map(|t| json!({"texto": t.texto, "cursiva": t.cursiva, "negrita": t.negrita, "volada": t.volada})).collect()
}

/// Cómo se escriben todas en el estilo pedido. El panel cambia solo las que vienen con `trozos`.
pub fn componer(v: &[Leido], marcas: &[Marca], refs: &[Referencia], estilo: &Estilo, idioma: &str, a_mano: bool) -> Value {
    let biblioteca = Biblioteca::de(refs);
    let mut obras = Obras::default();
    let mut vistas = HashSet::new();
    let mut citas = vec![];
    for (i, c) in v.iter().enumerate().filter(|x| campos::es_cita(&x.1.codigo)) {
        let Some((delante, mut valor)) = codigo::leer(&c.codigo) else { continue };
        let id: String = valor["citationID"].as_str().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).take(16).collect();
        let nombre = marcas.iter().find(|m| m.nombre.strip_prefix(campos::MARCA).and_then(|x| x.strip_prefix("n_")).is_some_and(|x| x.split('_').next() == Some(&id)));
        // copiar y pegar una cita repite su identificador; el marcador se queda con la primera
        let repetida = id.is_empty() || !vistas.insert(id.clone());
        if repetida {
            let otra = (1..).map(|n| identificador(&format!("{id}{n}"))).find(|x| !vistas.contains(x)).unwrap_or_default();
            vistas.insert(otra.clone());
            valor["citationID"] = json!(otra);
        }
        let nombre = nombre.filter(|_| !repetida);
        let items = valor["citationItems"].as_array().cloned().unwrap_or_default();
        let suyas: Option<Vec<Obra>> = items.iter().map(|x| Some((obras.apuntar(x, &biblioteca)?, codigo::una(x, nombre.is_some() && items.len() == 1)))).collect();
        let cambiada = codigo::a_mano(&valor, &c.texto) && !a_mano;
        citas.push((i, delante, valor, suyas.unwrap_or_default(), nombre, cambiada));
    }
    let pedidas: Vec<(&str, &[Obra])> = citas.iter().filter(|c| !c.3.is_empty()).map(|c| (v[c.0].texto.as_str(), c.3.as_slice())).collect();
    let mut hecho = citar::componer(&pedidas, &obras.refs, estilo, idioma);
    // una nota al pie o un número pegado a la palabra cambian el texto de alrededor: eso lo hace el motor sobre el archivo
    let por_archivo = estilo.de_notas() || hecho.citas.iter().any(|t| t.first().is_some_and(|x| x.volada));
    let mut escritas = std::mem::take(&mut hecho.citas).into_iter();
    let citas: Vec<Value> = citas
        .into_iter()
        .map(|(i, delante, mut valor, suyas, nombre, cambiada)| {
            let base = json!({"i": i, "antes": v[i].texto, "obras": suyas.iter().map(|o| o.0).collect::<Vec<_>>()});
            let con = |mas: Value| {
                let mut x = base.clone();
                x.as_object_mut().unwrap().extend(mas.as_object().cloned().unwrap_or_default());
                x
            };
            if suyas.is_empty() {
                return con(json!({"estado": "quieta", "motivo": "No lleva dentro los datos de la obra y no está en tu biblioteca."}));
            }
            let escrita = escritas.next().unwrap_or_default();
            if cambiada {
                return con(json!({"estado": "a_mano", "motivo": "La cambiaste a mano."}));
            }
            if por_archivo {
                // la recién puesta se escribe entre paréntesis, y el archivo la pasará a su sitio
                if valor["properties"]["plainCitation"].is_string() {
                    return con(json!({"estado": "viva", "motivo": ""}));
                }
                let cual = |r: &Referencia| if nombre.is_some() { format!("({})", r.anio_de_cita(false)) } else { formatos::cita_corta(r) };
                let corta = [Trozo { texto: suyas.iter().map(|o| cual(&obras.refs[o.0])).collect::<Vec<_>>().join(" "), ..Default::default() }];
                codigo::apuntar(&mut valor, &corta, 0);
                return con(json!({"estado": "viva", "motivo": "", "codigo": codigo::escribir(&delante, &valor), "trozos": trozos(&corta), "despues": corta[0].texto, "nombre": null}));
            }
            let (de_nombre, cuerpo) = if nombre.is_some() { partir(escrita, estilo.numerico()) } else { (vec![], escrita) };
            codigo::apuntar(&mut valor, &cuerpo, 0);
            poner_al_dia(&mut valor, &suyas, &obras, nombre.is_some(), false);
            let id = valor["citationID"].as_str().unwrap_or("").to_string();
            let nuevo = estilos::plano(&de_nombre);
            // el nombre que la persona cambió a mano se queda
            let suyo = nombre.filter(|m| m.nombre == marca(&id, &m.texto) && m.texto != nuevo).map(|m| json!({"de": m.nombre, "a": marca(&id, &nuevo), "texto": nuevo}));
            con(json!({"estado": "viva", "motivo": "", "codigo": codigo::escribir(&delante, &valor), "trozos": trozos(&cuerpo), "despues": estilos::plano(&cuerpo), "nombre": suyo}))
        })
        .collect();
    json!({
        "citas": citas, "por_archivo": por_archivo, "avisos": if por_archivo { vec![] } else { hecho.avisos },
        "obras": obras.refs.iter().zip(&obras.en).map(|(r, en)| json!({"cita": formatos::cita_corta(r), "titulo": r.titulo, "en_biblioteca": en.is_some()})).collect::<Vec<_>>(),
        "lista": hecho.lista.iter().map(|x| trozos(&estilos::de_html(&x.1))).collect::<Vec<_>>(), "codigo_lista": LISTA,
        "propiedad": {"nombre": paquete::NUESTRA, "valor": paquete::nuestra(estilo, idioma)}
    })
}

/// Las obras de la biblioteca que cita un campo, con la página que dice cada una: para mirar si respaldan la frase.
pub fn citadas(codigo_: &str, refs: &[Referencia]) -> Vec<(usize, Option<i64>)> {
    let b = Biblioteca::de(refs);
    let mut o = Obras::default();
    let Some((_, v)) = codigo::leer(codigo_) else { return vec![] };
    let items = v["citationItems"].as_array().cloned().unwrap_or_default();
    items.iter().filter_map(|x| {
        let i = o.apuntar(x, &b)?;
        let u = codigo::una(x, false);
        Some((o.en[i]?, u.parte.filter(|p| codigo::nombre_de(p.0) == "page").and_then(|p| p.1.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()))))
    }).collect()
}
