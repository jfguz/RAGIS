//! El informe de comprobar un manuscrito, para guardarlo fuera de RAGIS: página HTML o tabla CSV, en español o en inglés.
use crate::formatos::csv;
use crate::formatos::esc;
use crate::util::fecha;
use serde_json::Value;

/// Español e inglés de cada texto fijo.
type Par = (&'static str, &'static str);
const ESTADOS: [(&str, Par); 5] = [
    ("contradice", ("La fuente dice otra cosa", "The source says something else")),
    ("no_consta", ("No se encontró en la fuente", "Not found in the source")),
    ("sin_referencia", ("No está en la lista de referencias", "Not in the reference list")),
    ("sin_texto", ("Sin el texto del artículo", "Article text missing")),
    ("respalda", ("La fuente lo dice", "The source says it")),
];
const ESTILO: &str = "body{font:16px/1.55 Georgia,serif;max-width:46rem;margin:2.5rem auto;padding:0 1rem;color:#1c2430}h1{font-size:1.6rem}h2{font-size:1.15rem;margin-top:2.2rem}section{border-top:1px solid #d9dde3;padding:.8rem 0}b.e{font-family:system-ui;font-size:.8rem}.contradice,.sin_referencia{color:#a3221b}.no_consta{color:#8a5a00}.respalda{color:#1d6b3f}q{color:#465062}small{color:#5b6675;font-family:system-ui}li{margin:.4rem 0}";

pub fn en_csv(v: &Value, en: bool) -> String {
    let d = |(es, ing): Par| if en { ing } else { es };
    let t = |x: &Value| x.as_str().unwrap_or("").to_string();
    let cabecera = if en { ["Result", "Citation", "Sentence", "Reason", "What the source says", "Page"] } else { ["Resultado", "Cita", "Frase", "Motivo", "Lo que dice la fuente", "Página"] };
    let mut s = csv(&cabecera.map(String::from)) + "\n";
    for c in v["citas"].as_array().into_iter().flatten() {
        let estado = ESTADOS.iter().find(|e| c["estado"] == e.0).map_or(("Sin comprobar", "Not checked"), |e| e.1);
        s += &(csv(&[d(estado).into(), t(&c["cita"]), t(&c["frase"]), t(&c["motivo"]), t(&c["apoyo"]), c["pagina"].as_i64().map(|p| p.to_string()).unwrap_or_default()]) + "\n");
    }
    s
}

pub fn en_html(v: &Value, en: bool) -> String {
    let d = |es: &'static str, ing: &'static str| if en { ing } else { es };
    let t = |x: &Value| esc(x.as_str().unwrap_or(""));
    let n = |k: &str| v["resumen"][k].as_i64().unwrap_or(0);
    let titulo = format!("{} {}", d("Verificación de", "Check of"), t(&v["archivo"]));
    let recuento: String = ESTADOS.iter().rev().map(|(k, (es, ing))| format!("{}: <b>{}</b>. ", d(es, ing), n(k))).collect();
    let mut s = format!(
        "<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{titulo}</title><style>{ESTILO}</style><h1>{titulo}</h1><p><small>{} · RAGIS {} · {} {}</small></p><p>{recuento}</p><p><small>{}</small></p>",
        d("es", "en"),
        fecha(v["fecha"].as_i64().unwrap_or(0)),
        env!("CARGO_PKG_VERSION"),
        n("citas"),
        d("citas", "citations"),
        d("La comparación la hace un modelo de lenguaje con los pasajes más parecidos de cada artículo. Revisa tú cada aviso, y no des por buena una cita solo porque aquí salga en verde.", "A language model compares each sentence with the closest passages of the article. Check every notice yourself, and do not accept a citation only because it is green here.")
    );
    for (estado, (es, ing)) in ESTADOS {
        let de: Vec<&Value> = v["citas"].as_array().into_iter().flatten().filter(|c| c["estado"] == estado).collect();
        if de.is_empty() {
            continue;
        }
        s += &format!("<h2>{} ({})</h2>", d(es, ing), de.len());
        for c in de {
            s += &format!("<section><b class=\"e {estado}\">{}</b><br>{}", t(&c["cita"]), t(&c["frase"]));
            if c["motivo"].as_str().is_some_and(|m| !m.is_empty()) {
                s += &format!("<br><small>{}</small>", t(&c["motivo"]));
            }
            if c["apoyo"].as_str().is_some_and(|m| !m.is_empty()) {
                s += &format!("<br><q>{}</q>{}", t(&c["apoyo"]), c["pagina"].as_i64().map(|p| format!(" <small>p. {p}</small>")).unwrap_or_default());
            }
            s += "</section>";
        }
    }
    let lista = |titulo: &str, x: Vec<String>| if x.is_empty() { String::new() } else { format!("<h2>{titulo} ({})</h2><ul>{}</ul>", x.len(), x.iter().map(|l| format!("<li>{l}</li>")).collect::<String>()) };
    let todos = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let refs = |f: &dyn Fn(&Value) -> bool, nota: bool| -> Vec<String> { todos("referencias").iter().filter(|r| f(r)).map(|r| if nota { format!("{} <small>{}</small>", t(&r["texto"]), t(&r["nota"])) } else { t(&r["texto"]) }).collect() };
    s += &lista(d("Retractadas", "Retracted"), refs(&|r| r["retractada"] == true, false));
    s += &lista(d("DOI que no existen o son de otra obra", "DOIs that do not exist or belong to another work"), refs(&|r| matches!(r["doi_estado"].as_str(), Some("no_existe" | "discrepante")), true));
    s += &lista(d("Con datos distintos de los de Crossref", "With details that differ from Crossref"), refs(&|r| r["doi_estado"] == "parecida" || (r["doi_estado"] == "verificado" && r["retractada"] != true && r["nota"].as_str().is_some_and(|n| !n.is_empty())), true));
    s += &lista(d("En la lista, pero sin citar", "In the list but never cited"), refs(&|r| r["citada"] == false, false));
    let sin_doi = |r: &Value| r["doi"].as_str().unwrap_or("").is_empty();
    s += &lista(d("Crossref no las encuentra: comprueba que existen", "Not found in Crossref: check that they exist"), refs(&|r| r["doi_estado"] == "no_encontrada", false));
    s += &lista(d("Sin DOI", "Without a DOI"), refs(&|r| sin_doi(r) && !matches!(r["doi_estado"].as_str(), Some("no_encontrada" | "parecida")), true));
    let mal = todos("cuentas").iter().filter(|c| !matches!(c["estado"].as_str(), Some("ok" | "cero"))).map(|c| format!("{} <small>{} {}.</small>", t(&c["texto"]), d("Al calcularlo sale", "Recalculated:"), t(&c["sale"]))).collect();
    s += &lista(d("Cuentas que no cuadran", "Figures that do not add up"), mal);
    s += &lista(d("Hablan de estudios y no citan ninguno", "They mention studies and cite none"), todos("frases_sin_cita").iter().map(t).collect());
    s + "</html>"
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn informes() {
        let v = json!({"archivo": "tesis <1>.docx", "fecha": 1_797_632_182i64, "resumen": {"citas": 2, "respalda": 1, "contradice": 1},
            "citas": [{"estado": "contradice", "cita": "Li, 2020", "frase": "Sube <b>.", "motivo": "El pasaje dice que baja.", "apoyo": "It decreased.", "pagina": 3}, {"estado": "respalda", "cita": "Ro, 2019", "frase": "Es así.", "motivo": "", "apoyo": "So it is.", "pagina": null}],
            "referencias": [{"texto": "Li (2020). X.", "citada": true, "doi": "", "doi_estado": "sin_doi", "nota": "", "retractada": false}], "frases_sin_cita": ["Los estudios muestran mucho."],
            "cuentas": [{"estado": "cambia", "texto": "t(28) = 1.20, p < .05", "sale": "p = .240"}, {"estado": "ok", "texto": "bien", "sale": ""}]});
        let h = en_html(&v, false);
        assert!(h.contains("tesis &lt;1&gt;.docx") && !h.contains("Sube <b>") && h.contains("p. 3") && h.contains("Sin DOI (1)") && h.contains("Cuentas que no cuadran (1)"), "{h}");
        let h = en_html(&v, true);
        assert!(h.contains("Check of") && h.contains("The source says something else (1)") && h.contains("Recalculated: p = .240") && !h.contains("fuente"), "{h}");
        assert_eq!(en_csv(&v, false).lines().count(), 3);
        assert!(en_csv(&v, true).starts_with("Result,"));
    }
}
