//! Corregir el texto de una entrevista ya codificada (un nombre que se escapó, una errata) sin perder ni mover sus códigos: se
//! compara palabra a palabra con el que había, y cada recorte sigue sobre lo que sigue diciendo lo mismo.
use super::propios::trozos;
use super::sitio::{self, Texto, Tramo};
use crate::entrevistas::tiempos;
use crate::util::{ahora, malo, no_existe, sha256, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct Hecho {
    /// Recortes que decían algo que ha cambiado, y ahora dicen lo nuevo.
    pub cambian: usize,
    /// Recortes que no estaban en el texto tal cual: se quedan como estaban.
    pub sin_sitio: usize,
}

/// Cuántas palabras pueden cambiar. Más no es corregir, y comparar dos textos que no se parecen no lleva a ninguna parte.
const MAXIMO: usize = 3000;

/// Palabras enteras y signos sueltos, sin los espacios: todos son iguales, y el de «[Persona 2]» pasaría por el que seguía a «Raúl».
fn piezas(t: &[char]) -> Vec<Tramo> {
    let mut v: Vec<Tramo> = vec![];
    for (i, c) in t.iter().enumerate().filter(|x| !x.1.is_whitespace()) {
        match v.last_mut() {
            Some(u) if u.1 == i && c.is_alphanumeric() && t[u.0].is_alphanumeric() => u.1 = i + 1,
            _ => v.push((i, i + 1)),
        }
    }
    v
}

/// Qué piezas siguen: pares (vieja, nueva), con las menos diferencias posibles (Myers, 1986).
fn emparejar(a: &[&[char]], b: &[&[char]]) -> Option<Vec<(usize, usize)>> {
    let igual = |x: usize, y: usize| a[x] == b[y];
    let (n, m) = (a.len() as i64, b.len() as i64);
    let tope = MAXIMO as i64;
    let mut v = vec![0i64; 2 * MAXIMO + 3];
    let mut pasos: Vec<Vec<i64>> = vec![];
    let en = |k: i64| (k + tope + 1) as usize;
    let fin = 'fuera: {
        for d in 0..=tope.min(n + m) {
            pasos.push(v[en(-d - 1)..=en(d + 1)].to_vec());
            for k in (-d..=d).step_by(2) {
                let mut x = if k == -d || (k != d && v[en(k - 1)] < v[en(k + 1)]) { v[en(k + 1)] } else { v[en(k - 1)] + 1 };
                while x < n && x - k < m && igual(x as usize, (x - k) as usize) {
                    x += 1;
                }
                v[en(k)] = x;
                if x >= n && x - k >= m {
                    break 'fuera Some(d);
                }
            }
        }
        None
    }?;
    let mut pares = vec![];
    let (mut x, mut y) = (n, m);
    for d in (0..=fin).rev() {
        let antes = |k: i64| pasos[d as usize][(k + d + 1) as usize];
        let k = x - y;
        let previa = if k == -d || (k != d && antes(k - 1) < antes(k + 1)) { k + 1 } else { k - 1 };
        let (px, py) = if d == 0 { (0, 0) } else { (antes(previa), antes(previa) - previa) };
        while x > px && y > py && x > 0 && y > 0 && igual(x as usize - 1, y as usize - 1) {
            x -= 1;
            y -= 1;
            pares.push((x as usize, y as usize));
        }
        (x, y) = (px, py);
    }
    pares.reverse();
    Some(pares)
}

/// Dónde queda en el texto nuevo cada trozo del viejo.
struct Mudanza<'a> {
    viejo: &'a [char],
    nuevo: &'a [char],
    /// (trozo viejo, trozo nuevo) de las piezas que siguen, en orden.
    siguen: Vec<(Tramo, Tramo)>,
}

impl Mudanza<'_> {
    fn nueva<'a>(viejo: &'a [char], nuevo: &'a [char]) -> Option<Mudanza<'a>> {
        let (a, b) = (piezas(viejo), piezas(nuevo));
        let de = |t: &[Tramo], letras: &'a [char]| t.iter().map(|(x, y)| &letras[*x..*y]).collect::<Vec<_>>();
        let va: Vec<&[char]> = a.iter().map(|(x, y)| &viejo[*x..*y]).collect();
        let siguen = emparejar(&va, &de(&b, nuevo))?.into_iter().map(|(i, j)| (a[i], b[j])).collect();
        Some(Mudanza { viejo, nuevo, siguen })
    }

    /// Lo que empieza o acaba en algo cambiado coge el cambio entero. `None`: no queda nada de él.
    fn de(&self, (a, b): Tramo) -> Option<Tramo> {
        // la primera pieza que acaba después de `a`, y la última que empieza antes de `b`
        let i = self.siguen.partition_point(|(v, _)| v.1 <= a);
        let mut desde = match self.siguen.get(i) {
            Some((v, n)) if v.0 <= a => (n.0 + a - v.0).min(n.1),
            _ => i.checked_sub(1).map_or(0, |i| self.siguen[i].1 .1),
        };
        let j = self.siguen.partition_point(|(v, _)| v.0 < b);
        let mut hasta = match j.checked_sub(1).map(|j| self.siguen[j]) {
            Some((v, n)) if v.1 >= b => (n.0 + b - v.0).min(n.1),
            _ => self.siguen.get(j).map_or(self.nuevo.len(), |x| x.1 .0),
        };
        while desde < hasta && self.nuevo[desde].is_whitespace() {
            desde += 1;
        }
        while desde < hasta && self.nuevo[hasta - 1].is_whitespace() {
            hasta -= 1;
        }
        // un «🙂» o un «…» subrayados no tienen letras que perder: les basta con seguir ahí
        let letras = |t: &[char]| t.iter().any(|c| c.is_alphanumeric());
        let queda = self.nuevo.get(desde..hasta)?;
        (letras(queda) || (!queda.is_empty() && !letras(self.viejo.get(a..b).unwrap_or_default()))).then_some((desde, hasta))
    }
}

/// Dónde quedan esos trozos cuando el texto pasa de ser uno a ser otro. `None`: cambian demasiadas palabras.
pub fn mudar(viejo: &str, nuevo: &str, tramos: &[Tramo]) -> Option<Vec<Option<Tramo>>> {
    let (viejo, nuevo): (Vec<char>, Vec<char>) = (viejo.chars().collect(), nuevo.chars().collect());
    let m = Mudanza::nueva(&viejo, &nuevo)?;
    Some(tramos.iter().map(|t| m.de(*t)).collect())
}

/// ¿Es el mismo texto con algunas palabras cambiadas? Siguen al menos siete de cada diez.
pub fn parecidos(viejo: &str, nuevo: &str) -> bool {
    let (viejo, nuevo): (Vec<char>, Vec<char>) = (viejo.chars().collect(), nuevo.chars().collect());
    Mudanza::nueva(&viejo, &nuevo).is_some_and(|m| m.siguen.len() * 10 >= piezas(&viejo).len().max(piezas(&nuevo).len()) * 7)
}

/// El texto como se enseña para corregirlo, y su huella.
#[derive(Serialize)]
pub struct Actual {
    pub texto: String,
    pub huella: String,
}

pub fn leer(con: &Connection, doc: i64) -> Res<Actual> {
    let huella = con.query_row("SELECT hash FROM documentos WHERE id=? AND propio=1", [doc], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("Elige una entrevista u otro dato tuyo."))?;
    let v: Vec<String> = con.prepare("SELECT texto FROM pasajes WHERE doc_id=? ORDER BY orden")?.query_map([doc], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(Actual { texto: v.join("\n"), huella })
}

/// `antes`: la huella del texto que la persona tenía delante; si ya es otro, no se pisa.
pub fn corregir(con: &mut Connection, doc: i64, texto: &str, antes: &str) -> Res<Hecho> {
    let tx = con.transaction()?;
    let hash: String = tx.query_row("SELECT hash FROM documentos WHERE id=? AND propio=1", [doc], |r| r.get(0)).optional()?.ok_or_else(|| no_existe("Elige una entrevista u otro dato tuyo."))?;
    if hash != antes {
        return Err(malo("El texto cambió después de que lo abrieras. Copia lo tuyo, ábrelo otra vez y repite la corrección."));
    }
    let texto = texto.replace("\r\n", "\n");
    let v = trozos(&texto, 900);
    if v.is_empty() {
        return Err(malo("Hacen falta un título y algo de texto."));
    }
    let nueva = sha256(texto.as_bytes());
    if let Some(t) = tx.query_row("SELECT titulo FROM documentos WHERE hash=? AND id<>?", params![nueva, doc], |r| r.get::<_, String>(0)).optional()? {
        return Err(malo(format!("Ese texto ya está guardado como «{t}».")));
    }
    let (viejo, nuevo) = (Texto::de(&tx, doc)?, Texto::nuevo(&v.join("\n\n")));
    let mudanza = Mudanza::nueva(&viejo.letras, &nuevo.letras).ok_or_else(|| malo("Cambian demasiadas palabras de una vez. Si es la misma entrevista, corrígela y guárdala por partes; si es otra, añádela aparte."))?;
    let sitios = sitio::de_documento(&tx, doc, &viejo)?;
    let recortes: Vec<(i64, String)> = tx.prepare("SELECT id, texto FROM recortes WHERE doc_id=?")?.query_map([doc], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut hecho = Hecho { cambian: 0, sin_sitio: 0 };
    for (id, dice) in recortes {
        let Some(sitio) = sitios.get(&id) else {
            hecho.sin_sitio += 1;
            continue;
        };
        let Some(s) = mudanza.de(*sitio) else {
            let corto: String = dice.chars().take(120).collect();
            return Err(malo(format!("Así desaparece entero un recorte: «{corto}». Bórralo antes si es lo que quieres.")));
        };
        let (era, es) = (viejo.trozo(*sitio), nuevo.trozo(s));
        let sin_saltos = |t: &str| t.split('\n').filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
        if sin_saltos(&era) == sin_saltos(&es) {
            tx.execute("UPDATE recortes SET desde=?, hasta=? WHERE id=?", params![s.0, s.1, id])?;
        } else {
            hecho.cambian += 1;
            tx.execute("UPDATE recortes SET texto=?, desde=?, hasta=? WHERE id=?", params![es, s.0, s.1, id])?;
        }
    }
    // las partes en las que codificó una segunda persona se mueven con el texto; en una que se apartó, la que ya no dice nada se queda vacía en su sitio
    let segundas: Vec<(i64, String, bool)> = tx.prepare("SELECT id, unidades, apartada='' FROM cod_segundas WHERE doc_id=?")?.query_map([doc], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    for (id, u, cuenta) in segundas {
        let u: Vec<Tramo> = serde_json::from_str(&u).unwrap_or_default();
        // vacía seguiría contando en el acuerdo. No se dice cuál ni si está codificada: quien corrige aún no puede saberlo
        if cuenta && u.iter().any(|x| x.1 > x.0 && mudanza.de(*x).is_none()) {
            return Err(malo("Esta entrevista tiene una segunda codificación, y así desaparecería entera una de las partes que se comparan. Deja al menos una palabra en cada una."));
        }
        let u: Vec<Tramo> = u.into_iter().map(|x| mudanza.de(x).unwrap_or((0, 0))).collect();
        tx.execute("UPDATE cod_segundas SET unidades=? WHERE id=?", params![serde_json::json!(u).to_string(), id])?;
    }
    // el minuto de cada frase, también
    let mut marcas = tiempos::de(&tx, doc)?.into_iter().filter_map(|m| mudanza.de((m.desde, m.hasta)).map(|(desde, hasta)| tiempos::Marca { desde, hasta, ..m })).collect::<Vec<_>>();
    tiempos::con_voces(&nuevo.letras, &mut marcas);
    tiempos::poner(&tx, doc, &marcas)?;
    tx.execute("DELETE FROM pasajes WHERE doc_id=?", [doc])?;
    for (i, t) in v.iter().enumerate() {
        tx.execute("INSERT INTO pasajes(doc_id, orden, pagina, seccion, texto) VALUES (?,?,NULL,'',?)", params![doc, i as i64, t])?;
    }
    tx.execute("UPDATE documentos SET hash=?, caracteres=?, modificado=? WHERE id=?", params![nueva, texto.chars().count() as i64, ahora(), doc])?;
    tx.commit()?;
    Ok(hecho)
}

#[cfg(test)]
mod pruebas {
    use super::super::{guardar as crear, poner, propios, segunda, Ficha};
    use super::*;

    const TEXTO: &str = "E: ¿Está sola, Marta?\nP: Sí, sola. Marta me dicen todos.\nE: ¿Y los domingos?\nP: Los domingos, con mi hijo Raúl 🙂. Sí, sola.";

    fn base(texto: &str) -> (Connection, i64) {
        let mut con = crate::db::de_prueba("corregir");
        let doc = propios::guardar(&mut con, "P1", texto, "").unwrap();
        crear(&con, None, &Ficha { nombre: "Soledad".into(), ..Default::default() }).unwrap();
        (con, doc)
    }

    fn huella(con: &Connection, doc: i64) -> String {
        con.query_row("SELECT hash FROM documentos WHERE id=?", [doc], |r| r.get(0)).unwrap()
    }

    fn subrayar(con: &Connection, doc: i64, (a, b): Tramo) -> i64 {
        let t = Texto::de(con, doc).unwrap();
        con.execute("INSERT INTO recortes(doc_id,texto,creado,desde,hasta) VALUES (?,?,0,?,?)", params![doc, t.trozo((a, b)), a, b]).unwrap();
        let r = con.last_insert_rowid();
        poner(con, r, &[1]).unwrap();
        r
    }

    /// Lo que dice cada recorte, y si su sitio dice eso mismo.
    fn dicen(con: &Connection, doc: i64) -> Vec<String> {
        let t = Texto::de(con, doc).unwrap();
        let mut st = con.prepare("SELECT r.texto, r.desde, r.hasta, (SELECT count(*) FROM recorte_codigos WHERE recorte_id=r.id) FROM recortes r WHERE doc_id=? ORDER BY id").unwrap();
        st.query_map([doc], |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?, r.get::<_, usize>(2)?, r.get::<_, i64>(3)?)))
            .unwrap()
            .map(|x| {
                let (dice, a, b, codigos) = x.unwrap();
                assert_eq!((t.trozo((a, b)).replace("\n\n", "\n"), codigos), (dice.replace("\n\n", "\n"), 1));
                dice
            })
            .collect()
    }

    #[test]
    fn quitar_un_nombre_no_mueve_los_codigos() {
        let (mut con, doc) = base(TEXTO);
        let en = |que: &str, vez: usize| {
            let a = TEXTO.match_indices(que).nth(vez).map(|(i, _)| TEXTO[..i].chars().count()).unwrap();
            (a, a + que.chars().count())
        };
        for (que, vez) in [("Sí, sola.", 1), ("Marta me dicen", 0), ("con mi hijo Raúl 🙂.", 0), ("sola, Marta?\nP: Sí", 0), ("Raúl", 0)] {
            subrayar(&con, doc, en(que, vez));
        }
        let id = segunda::empezar(&con, doc, "Beto", "parrafo", "E").unwrap();
        // se quitan los nombres, se corrige una errata y se añade algo al principio
        let nuevo = format!("(Suena el timbre.)\n{}", TEXTO.replace("Marta", "[Persona 1]").replace("Raúl", "[Persona 2]").replace("los domingos?", "los domingos por la tarde?"));
        let h = huella(&con, doc);
        let hecho = corregir(&mut con, doc, &nuevo, &h).unwrap();
        assert_eq!(hecho, Hecho { cambian: 4, sin_sitio: 0 });
        assert_eq!(dicen(&con, doc), ["Sí, sola.", "[Persona 1] me dicen", "con mi hijo [Persona 2] 🙂.", "sola, [Persona 1]?\nP: Sí", "[Persona 2]"]);
        let t = Texto::de(&con, doc).unwrap();
        let ultimo: usize = con.query_row("SELECT hasta FROM recortes WHERE id=1", [], |r| r.get(0)).unwrap();
        assert_eq!(ultimo, t.letras.len(), "la segunda vez que lo dice, no la primera");
        let s = segunda::obtener(&con, id).unwrap();
        let partes: Vec<String> = segunda::suya(&con, &s).unwrap()["unidades"].as_array().unwrap().iter().map(|u| u["texto"].as_str().unwrap().to_string()).collect();
        assert_eq!(partes, ["P: Sí, sola. [Persona 1] me dicen todos.", "P: Los domingos, con mi hijo [Persona 2] 🙂. Sí, sola."]);
        // el nombre ya no está en ningún sitio del que se busque
        let queda: i64 = con.query_row("SELECT (SELECT count(*) FROM pasajes_fts WHERE pasajes_fts MATCH 'marta') + (SELECT count(*) FROM recortes WHERE texto LIKE '%Marta%')", [], |r| r.get(0)).unwrap();
        assert_eq!(queda, 0);
    }

    /// El nombre que se quita no se queda en un hueco del archivo de la base, ni en el índice de palabras.
    #[test]
    fn el_nombre_quitado_no_queda_en_el_archivo() {
        let largo: String = (0..400).map(|i| format!("P: Zebulonia dijo la frase {i} sin más.\n")).collect();
        let (mut con, doc) = base(&largo);
        let ruta = std::path::PathBuf::from(con.path().unwrap());
        let hay = |con: &Connection| {
            con.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
            String::from_utf8_lossy(&std::fs::read(&ruta).unwrap()).to_lowercase().matches("zebulonia").count()
        };
        assert!(hay(&con) > 0, "antes sí está");
        let antes = leer(&con, doc).unwrap();
        corregir(&mut con, doc, &largo.replace("Zebulonia", "Ella"), &antes.huella).unwrap();
        assert_eq!(hay(&con), 0);
    }

    /// Un recorte de solo signos no impide corregir otra frase, y no se vacía una parte que ya codificó otra persona.
    #[test]
    fn ni_los_emojis_ni_las_partes_comparadas_se_pierden() {
        let (mut con, doc) = base(TEXTO);
        let en = |t: &str, que: &str| t.find(que).map(|i| t[..i].chars().count()).unwrap();
        let r = subrayar(&con, doc, (en(TEXTO, "🙂"), en(TEXTO, "🙂") + 1));
        let nuevo = TEXTO.replace("Marta me dicen", "Así me dicen");
        let h = huella(&con, doc);
        corregir(&mut con, doc, &nuevo, &h).unwrap();
        let (t, a): (String, usize) = con.query_row("SELECT texto, desde FROM recortes WHERE id=?", [r], |f| Ok((f.get(0)?, f.get(1)?))).unwrap();
        assert_eq!((t.as_str(), a), ("🙂", en(&nuevo, "🙂")));

        con.execute("DELETE FROM recortes", []).unwrap();
        let id = segunda::empezar(&con, doc, "Eva", "parrafo", "E").unwrap();
        let (antes, h) = (con.query_row("SELECT unidades FROM cod_segundas WHERE id=?", [id], |f| f.get::<_, String>(0)).unwrap(), huella(&con, doc));
        let sin_una = nuevo.replace("P: Sí, sola. Así me dicen todos.\n", "");
        assert!(format!("{:?}", corregir(&mut con, doc, &sin_una, &h).err().unwrap()).contains("segunda codificación"));
        assert_eq!((antes, h), (con.query_row("SELECT unidades FROM cod_segundas WHERE id=?", [id], |f| f.get::<_, String>(0)).unwrap(), huella(&con, doc)), "no se guarda nada a medias");
    }

    #[test]
    fn lo_que_no_es_corregir_no_se_hace() {
        let (mut con, doc) = base(TEXTO);
        subrayar(&con, doc, (25, 34));
        let h = huella(&con, doc);
        let e = corregir(&mut con, doc, &TEXTO.replace(" Sí, sola.", ""), &h).unwrap_err();
        assert!(e.1.contains("«Sí, sola.»"), "{}", e.1);
        assert!(corregir(&mut con, doc, TEXTO, "otra").is_err() && corregir(&mut con, doc, " \n", &h).is_err());
        let otro: String = (0..4000).map(|i| format!("w{i} ")).collect();
        assert!(corregir(&mut con, doc, &otro, &h).is_err());
        assert_eq!((huella(&con, doc), dicen(&con, doc)), (h, vec!["Sí, sola.".to_string()]), "si no se hace, todo sigue igual");
    }

    /// Muchas correcciones al azar en un texto largo: lo subrayado que no se toca dice lo mismo, y su sitio también.
    #[test]
    fn al_azar_lo_que_no_se_toca_no_se_mueve() {
        let mut x = 20261225u64;
        let mut azar = move |n: usize| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 33) as usize % n
        };
        for _ in 0..12 {
            // palabras distintas, para saber cuál es cuál; con renglones de largos distintos, varios pasajes
            let palabras: Vec<String> = (0..1500).map(|i| format!("p{i}é{}", if azar(12) == 0 { ".\n" } else { " " })).collect();
            let (mut con, doc) = base(&palabras.concat());
            let t = Texto::de(&con, doc).unwrap();
            let mut tocar: Vec<bool> = vec![true; 1500];
            for _ in 0..25 {
                let (a, n) = (azar(1480), 1 + azar(15));
                tocar[a..a + n].fill(false);
                let s = t.buscar(&palabras[a..a + n].concat()).unwrap();
                subrayar(&con, doc, s);
            }
            let antes = dicen(&con, doc);
            let nuevo: String = palabras.iter().zip(&tocar).map(|(p, si)| match azar(20) { 0 if *si => String::new(), 1 if *si => format!("[Persona {}] y {p}", azar(9)), 2 if *si => "otra cosa\n".into(), _ => p.clone() }).collect();
            let h = huella(&con, doc);
            assert_eq!(corregir(&mut con, doc, &nuevo, &h).unwrap().sin_sitio, 0);
            let limpio = |v: Vec<String>| v.into_iter().map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
            assert_eq!(limpio(dicen(&con, doc)), limpio(antes));
        }
    }
}
