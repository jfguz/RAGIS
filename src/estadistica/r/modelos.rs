//! Los guiones de R de los modelos con lavaan: ecuaciones estructurales e invarianza.
use super::{cadena, comentario, llano, nota, vector, Nombres, Pedido};
use crate::estadistica::ecuaciones;
use std::collections::{BTreeMap, BTreeSet};

/// Los nombres de los factores que R acepta, y un comentario con los que cambian.
fn factores<'a>(f: impl Iterator<Item = &'a str>, usados: &mut BTreeSet<String>) -> (BTreeMap<String, String>, String) {
    let (mut v, mut dice) = (BTreeMap::new(), String::new());
    for nombre in f {
        let corto = llano(nombre, usados);
        if corto != nombre {
            dice += &format!("# {corto}: {}\n", comentario(nombre));
        }
        v.insert(nombre.to_string(), corto);
    }
    (v, dice)
}

pub fn ecuaciones(p: &Pedido, n: &Nombres, usados: &mut BTreeSet<String>, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let Ok(m) = ecuaciones::leer(op["ecuaciones"]["texto"].as_str().unwrap_or("")) else { return String::new() };
    let (mut nombres, dice) = factores(m.factores.iter().map(String::as_str), usados);
    nombres.extend(n.iter().map(|(k, v)| (k.to_string(), v.clone())));
    let fiml = op["faltan"] == "fiml";
    let extra = if fiml { ", missing = \"ml\", fixed.x = FALSE" } else if m.x_fijas { "" } else { ", fixed.x = FALSE" };
    let que = format!(
        "estimator = {}{}",
        cadena(if op["estimador"] == "ml" { "ML" } else { "MLR" }),
        extra
    );
    let mut s = format!("{dice}modelo <- '\n{}\n'\nm <- sem(modelo, data = d, {que})\n", ecuaciones::para_lavaan(&m, &nombres));
    s += "print(summary(m, fit.measures = TRUE, standardized = TRUE, rsquare = TRUE))\nestandar <- standardizedSolution(m)\nprint(estandar)\nindices <- fitMeasures(m)\nprint(head(sort(residuals(m, type = \"cor.bentler\")$cov[lower.tri(diag(length(lavNames(m))))], decreasing = TRUE), 5))\n";
    let b = op["remuestras"].as_str().and_then(|x| x.parse::<u32>().ok()).unwrap_or(0);
    if b > 0 && !(m.efectos.is_empty() && m.define.is_empty()) {
        s += &nota(en, "El intervalo de los efectos indirectos sale de remuestras al azar: cambia un poco cada vez y no es el de RAGIS cifra a cifra.", "The interval of the indirect effects comes from random resamples: it changes slightly each time and is not RAGIS’s digit by digit.");
        s += &format!("set.seed(20260101)\nremuestras <- sem(modelo, data = d{extra}, se = \"bootstrap\", bootstrap = {b})\nefectos <- subset(parameterEstimates(remuestras, boot.ci.type = \"perc\"), op == \":=\")\nprint(efectos)\n");
    }
    s
}

pub fn invarianza(p: &Pedido, n: &Nombres, g: &str, usados: &mut BTreeSet<String>, en: bool) -> String {
    let op = &p.parametros["opciones"];
    let fs: Vec<(&str, Vec<&str>)> = op["modelo"].as_array().into_iter().flatten().map(|f| (f["nombre"].as_str().unwrap_or("F"), f["items"].as_array().into_iter().flatten().filter_map(|x| n.get(x.as_str()?).map(String::as_str)).collect())).collect();
    let mut dice = String::new();
    let mut modelo = String::new();
    let mut de_item = BTreeMap::new();
    for (nombre, items) in &fs {
        // dos factores pueden llamarse igual: uno a uno
        let (corto, d) = factores(std::iter::once(*nombre), usados);
        dice += &d;
        items.iter().for_each(|i| {
            de_item.insert(*i, corto[*nombre].clone());
        });
        modelo += &format!("  {} =~ {}\n", corto[*nombre], items.join(" + "));
    }
    let lista = |k: &str| op["parcial"][k].as_array().into_iter().flatten().filter_map(|x| n.get(x.as_str()?).map(String::as_str)).collect::<Vec<_>>();
    let (cargas, interceptos, residuos) = (lista("cargas"), lista("interceptos"), lista("residuos"));
    let de_cargas = cargas.iter().map(|i| format!("{} =~ {i}", de_item[i]));
    let libres: Vec<String> = de_cargas.chain(interceptos.iter().map(|i| format!("{i} ~ 1"))).chain(residuos.iter().map(|i| format!("{i} ~~ {i}"))).collect();
    let parcial = if libres.is_empty() { String::new() } else { format!("libres <- {}   # {}\n", vector(&libres), if en { "partial invariance" } else { "invarianza parcial" }) };
    let que = format!(
        ", group = {}, group.label = levels(d${g}), std.lv = TRUE, estimator = {}{}",
        cadena(g),
        cadena(if op["estimador"] == "ml" { "ML" } else { "MLR" }),
        if op["faltan"] == "fiml" { ", missing = \"ml\"" } else { "" }
    );
    let iguales = |v: &[&str]| format!(", group.equal = {}{}", vector(v), if libres.is_empty() { "" } else { ", group.partial = libres" });
    let con_grupo = if op["faltan"] == "fiml" { format!("d <- droplevels(d[!is.na(d${g}), ])\n") } else { String::new() };
    format!(
        "{dice}{con_grupo}modelo <- '\n{modelo}'\n{parcial}configural <- cfa(modelo, data = d{que})\nmetrica <- cfa(modelo, data = d{que}{})\nescalar <- cfa(modelo, data = d{que}{})\nestricta <- cfa(modelo, data = d{que}{})\n",
        iguales(&["loadings"]),
        iguales(&["loadings", "intercepts"]),
        iguales(&["loadings", "intercepts", "residuals"])
    ) + "pasos <- list(configural = configural, metrica = metrica, escalar = escalar, estricta = estricta)
indices <- sapply(pasos, fitMeasures)
print(round(indices[grep(\"^(chisq|df|pvalue|cfi|rmsea|srmr)\", rownames(indices)), ], 3))
comparacion <- lavTestLRT(configural, metrica, escalar, estricta)
print(comparacion)
"
        + &nota(en, "Las medias de los factores frente al primer grupo, en desviaciones típicas de ese grupo.", "Factor means against the first group, in standard deviations of that group.")
        + "medias <- subset(parameterEstimates(escalar), op == \"~1\" & lhs %in% lavNames(escalar, \"lv\"))
print(medias)
"
}
