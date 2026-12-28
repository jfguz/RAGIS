use super::*;

fn base() -> Connection {
    let con = crate::db::de_prueba("codigos");
    con.execute_batch(
        "INSERT INTO documentos(id,tipo,titulo,autores,anio,propio,creado,modificado) VALUES
          (1,'texto','Sentido y jubilación','Soto, Ana; Paz, Luis',2020,0,0,0), (2,'texto','Entrevista 1','',NULL,1,0,0), (3,'referencia','Libro','Frankl, V.',1946,0,0,0);
         INSERT INTO pasajes(doc_id,orden,pagina,seccion,texto) VALUES (1,0,1,'','El sentido de vida protege la sa-\nlud. La jubilación cambia los días.'), (1,1,2,'','Los nietos dan alegría 😀 y compañía.');
         INSERT INTO recortes(id,doc_id,pagina,texto,nota,creado) VALUES
          (1,1,1,'El sentido de vida protege la salud. La jubilación cambia los días.','clave',10), (2,1,1,'La jubilación cambia los días.','',11),
          (3,1,2,'compañía','',12), (4,2,NULL,'me siento útil','',13), (5,3,4,'Quien tiene un porqué','',14);",
    )
    .unwrap();
    con
}

fn nuevo(con: &Connection, nombre: &str, padre: Option<i64>) -> i64 {
    guardar(con, None, &Ficha { nombre: nombre.into(), padre_id: padre, ..Default::default() }).unwrap()
}

#[test]
fn arbol_de_codigos() {
    let mut con = base();
    let (fuentes, familia) = (nuevo(&con, "  Fuentes  de sentido ", None), nuevo(&con, "Pérdidas", None));
    let nietos = nuevo(&con, "Nietos", Some(fuentes));
    let v = codigos(&con).unwrap();
    assert_eq!(v.iter().map(|c| c.nombre.as_str()).collect::<Vec<_>>(), ["Fuentes de sentido", "Nietos", "Pérdidas"]);
    assert_eq!(v[1].color, v[0].color); // hereda el color
    assert!(guardar(&con, None, &Ficha { nombre: "pérdidas".to_uppercase(), ..Default::default() }).is_ok()); // con otra letra en mayúscula acentuada SQLite no las iguala
    assert!(guardar(&con, None, &Ficha { nombre: "NIETOS".into(), padre_id: Some(fuentes), ..Default::default() }).is_err());
    assert!(guardar(&con, Some(fuentes), &Ficha { nombre: "Fuentes".into(), padre_id: Some(nietos), ..Default::default() }).is_err(), "daría la vuelta");
    poner(&con, 1, &[fuentes, familia, familia]).unwrap();
    poner(&con, 3, &[nietos]).unwrap();
    assert!(poner(&con, 3, &[999]).is_err());
    poner(&con, 3, &[nietos]).unwrap();
    // el código de arriba enseña también lo de los que cuelgan de él
    let f = |codigo| Filtro { codigo: Some(codigo), ..Default::default() };
    assert_eq!(recortes(&con, &f(fuentes)).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), [1, 3]);
    assert_eq!(recortes(&con, &Filtro { ambito: "sin".into(), ..Default::default() }).unwrap().len(), 3);
    assert_eq!(recortes(&con, &Filtro { ambito: "propios".into(), ..Default::default() }).unwrap()[0].id, 4);
    assert_eq!(recortes(&con, &Filtro { q: "jubilacion".into(), doc: Some(1), ..Default::default() }).unwrap().len(), 3); // también por el título
    assert_eq!(rutas(&codigos(&con).unwrap())[&nietos], "Fuentes de sentido › Nietos");
    unir(&mut con, familia, fuentes).unwrap();
    assert_eq!(recortes(&con, &f(fuentes)).unwrap()[0].codigos, [fuentes]);
    borrar(&con, fuentes).unwrap();
    let v = codigos(&con).unwrap();
    assert!(v.iter().any(|c| c.nombre == "Nietos" && c.padre_id.is_none()));
    assert_eq!(recortes(&con, &Filtro::default()).unwrap().len(), 5, "borrar un código no borra recortes");
}

#[test]
fn tabla_y_coincidencias() {
    let con = base();
    let (a, b, c) = (nuevo(&con, "A", None), nuevo(&con, "B", None), nuevo(&con, "C", None));
    poner(&con, 1, &[a]).unwrap(); // el recorte 2 está dentro del 1
    poner(&con, 2, &[b, c]).unwrap();
    poner(&con, 4, &[a, c]).unwrap();
    let t = tabla(&con, "").unwrap();
    assert_eq!(t.casillas, [(a, 1, 1), (a, 2, 1), (b, 1, 1), (c, 1, 1), (c, 2, 1)]);
    assert_eq!(t.juntos, [(a, c, 2), (a, b, 1), (b, c, 1)]);
    assert_eq!(tabla(&con, "literatura").unwrap().documentos.len(), 1);
    let s = tabla_csv(&con, "").unwrap();
    assert!(s.starts_with("\u{feff}codigo,Entrevista 1,\"Soto & Paz, 2020\"") && s.contains("\nC,1,1"), "{s}");
    assert!(a_csv(&con, &Filtro::default()).unwrap().contains("\"B; C\",Sentido y jubilación,"));
}

#[test]
fn memos_y_proyecto_refi() {
    let con = base();
    let (a, b) = (nuevo(&con, "Sentido & vida", None), nuevo(&con, "Familia", None));
    let hijo = nuevo(&con, "Nietos", Some(b));
    poner(&con, 1, &[a]).unwrap();
    poner(&con, 3, &[a, hijo]).unwrap();
    let m = guardar_memo(&con, None, &Memo { titulo: "Idea".into(), texto: "La <pérdida> pesa".into(), doc_id: Some(1), ..Default::default() }).unwrap();
    guardar_memo(&con, Some(m), &Memo { titulo: "Idea 1".into(), texto: "La <pérdida> pesa".into(), doc_id: Some(1), codigo_id: Some(a), ..Default::default() }).unwrap();
    assert!(guardar_memo(&con, None, &Memo::default()).is_err() && guardar_memo(&con, Some(99), &Memo { titulo: "x".into(), ..Default::default() }).is_err());
    assert_eq!(memos(&con).unwrap()[0].documento, "Sentido y jubilación");

    let p = refi::proyecto(&con, "Tesis", "").unwrap();
    assert_eq!((p.documentos, p.recortes, p.aparte), (3, 5, 2)); // la entrevista no tiene pasajes y el libro es solo una referencia
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(p.bytes)).unwrap();
    let mut leer = |n: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(n).unwrap(), &mut s).unwrap();
        s
    };
    let xml = leer("project.qde");
    // cada recorte señala exactamente su texto dentro del documento, contando caracteres
    let sel = regex::Regex::new(r#"<PlainTextSelection guid="[^"]+" name="([^"]*)" startPosition="(\d+)" endPosition="(\d+)""#).unwrap();
    let mut vistos = 0;
    for f in xml.split("<TextSource ").skip(1) {
        let g = f.split("internal://").nth(1).unwrap().split('"').next().unwrap();
        let t: Vec<char> = leer(&format!("Sources/{g}")).chars().collect();
        for c in sel.captures_iter(f) {
            let trozo: String = t[c[2].parse::<usize>().unwrap()..c[3].parse::<usize>().unwrap()].iter().collect();
            let letras = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            assert!(letras(&trozo).starts_with(&letras(&c[1])), "{trozo:?} {:?}", &c[1]);
            vistos += 1;
        }
    }
    assert_eq!(vistos, 5);
    assert!(xml.contains("name=\"Sentido &amp; vida\"") && xml.contains("name=\"Nietos\" isCodable=\"true\" color=\"#d9480f\"></Code></Code><Code ") && xml.contains("</Codes></CodeBook><Sources>"), "{xml}");
    assert_eq!(xml.matches("<CodeRef ").count(), 3);
    let nota = xml.split("<Note ").nth(1).unwrap().split("internal://").nth(1).unwrap().split('"').next().unwrap();
    assert_eq!(leer(&format!("Sources/{nota}")), "La <pérdida> pesa\n\n[Sentido y jubilación · Sentido & vida]");
}

#[test]
fn quita_los_datos_personales() {
    use propios::*;
    let t = "Entrevistador: ¿Cómo se llama?\nMe llamo Carmen Soto y vivo en Barranco. Mi nieta Lucía me visita. Carmen, la vecina, también.\nMi correo es c.soto@mail.com, el DNI 45678912 y el teléfono +51 987 654 321. Nací el 3 de mayo de 1950.\nLa carmenza no se toca. Gracias a Dios estoy bien.";
    let forma = por_forma(t);
    let tipos: Vec<&str> = forma.iter().map(|x| x.1).collect();
    assert_eq!(tipos, ["correo", "documento", "fecha", "telefono"], "{forma:?}");
    let nombres = nombres::por_su_forma(t);
    assert!([("Carmen Soto", "persona"), ("Barranco", "lugar"), ("Lucía", "persona")].iter().all(|n| nombres.contains(&(n.0.to_string(), n.1))), "{nombres:?}");
    let mut hallado: Vec<(String, String)> = forma.into_iter().map(|(a, b)| (a, b.to_string())).collect();
    hallado.extend([("Carmen Soto", "persona"), ("Barranco", "lugar"), ("Lucía", "persona"), ("Inventado", "persona"), ("x", "raro")].map(|(a, b)| (a.to_string(), b.to_string())));
    let c = proponer(t, hallado);
    assert!(!c.iter().any(|x| x.texto == "Inventado" || x.texto == "x"));
    let por = |n: &str| c.iter().find(|x| x.texto == n).unwrap().por.clone();
    assert_eq!(por("Carmen"), por("Carmen Soto"));
    assert_ne!(por("Lucía"), por("Carmen"));
    let s = aplicar(t, &c);
    assert!(s.contains("Me llamo [Persona 1] y vivo en [Lugar 1]. Mi nieta [Persona 2] me visita. [Persona 1], la vecina"), "{s}");
    assert!(s.contains("[Correo 1]") && s.contains("DNI [Documento 1]") && s.contains("[Teléfono 1]") && s.contains("Nací el [Fecha 1].") && s.contains("La carmenza no"), "{s}");
}

/// Sin modelo: quien habla, un nombre al empezar la frase o en mayúsculas, y los centros y sitios como lo que son.
#[test]
fn los_nombres_de_pila_tambien() {
    use propios::*;
    let t = "Entrevistadora: Cuénteme de su semana.\nRosalía Quintana: Los martes voy al Hospital San Jacinto y después al club Los Teros.\nEntrevistadora: ¿Y su marido?\nROSALÍA: Evaristo Lemos murió hace dos años. Evaristo era de Tacuarembó. Vivíamos en la calle Rivera Norte.\nPregunta 3: ¿Qué la sostiene?\nRosalia: Después de eso, mi nieta. Matilde viene los domingos. La soledad pesa, pero Dios ayuda.\nE: Gracias.";
    let hallado: Vec<(String, String)> = por_forma(t).into_iter().chain(nombres::por_su_forma(t)).map(|(a, b)| (a, b.to_string())).collect();
    let c = proponer(t, hallado);
    let s = aplicar(t, &c);
    for n in ["Rosal", "ROSAL", "Quintana", "Evaristo", "Lemos", "Matilde", "Jacinto", "Teros", "Rivera", "Norte"] {
        assert!(!s.contains(n), "queda «{n}»: {s}");
    }
    for bien in ["Entrevistadora: Cuénteme", "Pregunta 3:", "E: Gracias", "Después de eso", "La soledad pesa", "Los martes voy al [Centro ", "y después al [Centro ", "en la calle [Lugar 1]."] {
        assert!(s.contains(bien), "falta «{bien}»: {s}");
    }
    let de = |n: &str| c.iter().find(|x| x.texto == n).unwrap_or_else(|| panic!("falta {n}: {c:?}")).por.clone();
    assert!(de("Rosalía") == de("Rosalía Quintana") && de("ROSALÍA") == de("Rosalía") && de("Rosalia") == de("Rosalía") && de("Evaristo") != de("Rosalía"), "{c:?}");
}

#[test]
fn los_datos_propios_van_aparte() {
    let mut con = base();
    let largo = "Una respuesta larga sobre los días. ".repeat(30);
    let id = propios::guardar(&mut con, "Entrevista 2", &format!("E: ¿Sí?\nP: No.\n\n{largo}\nP: Fin."), "Oleada 1").unwrap();
    assert!(propios::guardar(&mut con, "Otra", &format!("E: ¿Sí?\nP: No.\n\n{largo}\nP: Fin."), "").is_err(), "el mismo texto");
    assert!(propios::guardar(&mut con, "", "algo", "").is_err());
    let ps: Vec<String> = crate::biblioteca::pasajes_de(&con, id).unwrap().into_iter().map(|p| p.texto).collect();
    assert_eq!(ps.join("\n").lines().count(), 4, "no se pierde ninguna línea");
    let lista = |tipo: &str| crate::biblioteca::listar(&con, &crate::biblioteca::Filtro { tipo: tipo.into(), ..Default::default() }).unwrap().iter().map(|d| d.id).collect::<Vec<_>>();
    assert!(!lista("").contains(&id) && !lista("texto").contains(&id) && lista("propio").contains(&id));
}

/// Lo que se escribió sobre una entrevista es de los datos del estudio, y lo sigue siendo cuando la entrevista se borra.
#[test]
fn el_memo_de_una_entrevista_borrada_sigue_siendo_suyo() {
    let con = base();
    let memo = |titulo: &str, doc: Option<i64>| guardar_memo(&con, None, &Memo { titulo: titulo.into(), texto: "La llama Rosita".into(), doc_id: doc, ..Default::default() }).unwrap();
    let (suyo, libre, articulo) = (memo("Entrevista", Some(2)), memo("Idea", None), memo("Artículo", Some(1)));
    con.execute("DELETE FROM documentos WHERE id=2", []).unwrap();
    // quitarle el documento o corregirlo tampoco lo suelta; unirlo a un artículo, sí
    guardar_memo(&con, Some(suyo), &Memo { titulo: "Entrevista".into(), texto: "Otra cosa".into(), ..Default::default() }).unwrap();
    let de = |con: &Connection| memos(con).unwrap().into_iter().filter(|m| m.propio).map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(de(&con), [suyo]);
    let otra = crate::db::abrir(std::path::Path::new(con.path().unwrap())).unwrap();
    crate::equipos::participantes::apartar(&otra, &[]).unwrap();
    let mut ve: Vec<i64> = memos(&otra).unwrap().iter().map(|m| m.id).collect();
    ve.sort();
    assert_eq!(ve, [libre, articulo], "quien no tiene «Datos del estudio» no lo ve");
    assert!(crate::equipos::participantes::los_nombra(&con, &format!("memos/{suyo}"), &[], None).unwrap());
    let nota = |con: &Connection| crate::obsidian::contenido::notas(con, "", "http://x", false).unwrap().iter().any(|n| n.cuerpo.contains("Otra cosa"));
    assert!(!nota(&con), "tampoco sale a Obsidian");
    guardar_memo(&con, Some(suyo), &Memo { titulo: "Entrevista".into(), doc_id: Some(1), ..Default::default() }).unwrap();
    assert!(de(&con).is_empty());
}

/// Una base de antes: el memo se quedó sin documento y nada decía de quién era. El archivo de auditoría lo sabe.
#[test]
fn los_memos_huerfanos_de_antes_se_reconocen() {
    let con = base();
    con.execute_batch(
        r#"ALTER TABLE memos DROP COLUMN propio;
        INSERT INTO memos(id,titulo,texto,doc_id,creado,modificado) VALUES (1,'De una entrevista','x',2,100,100),(2,'Huérfano al crearlo','x',NULL,200,900),(3,'Huérfano al editarlo','x',NULL,300,900),(4,'Libre','x',NULL,400,400),(5,'De un artículo','x',1,500,500),(6,'Suelto de un artículo','x',NULL,600,600);
        INSERT INTO auditoria(id,fecha,accion,ruta,detalle,huella) VALUES (1,201,'Escribir un memo','/api/memos','{"codigo_id":null,"doc_id":77,"texto":"x","titulo":"y"}',''),
          (2,900,'Editar un memo','/api/memos/3','{"codigo_id":4,"doc_id":77,"texto":"cortado… [4000 caracteres',''), (3,400,'Escribir un memo','/api/memos','{"doc_id":null,"titulo":"Libre"}',''),
          (4,600,'Escribir un memo','/api/memos','{"doc_id":1,"titulo":"y"}','');"#,
    )
    .unwrap();
    tablas::preparar(&con).unwrap();
    let suyos = || con.prepare("SELECT id FROM memos WHERE propio=1 ORDER BY id").unwrap().query_map([], |r| r.get::<_, i64>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(suyos(), [1, 2, 3]);
    // una sola vez: lo que la persona decida después se respeta
    con.execute("UPDATE memos SET propio=0 WHERE id=2", []).unwrap();
    tablas::preparar(&con).unwrap();
    assert_eq!(suyos(), [1, 3]);
}

/// Lo que se exporta como «Artículos» no lleva nada de una entrevista, tampoco lo que se escribió sobre ella.
#[test]
fn el_refi_de_los_articulos_no_lleva_memos_de_entrevistas() {
    let con = base();
    let a = nuevo(&con, "A", None);
    poner(&con, 1, &[a]).unwrap();
    for (t, doc) in [("De la entrevista", Some(2)), ("Del artículo", Some(1)), ("Libre", None)] {
        guardar_memo(&con, None, &Memo { titulo: t.into(), texto: format!("texto {t}"), doc_id: doc, codigo_id: Some(a), ..Default::default() }).unwrap();
    }
    let lleva = |ambito: &str| {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(refi::proyecto(&con, "T", ambito).unwrap().bytes)).unwrap();
        let mut todo = String::new();
        for i in 0..z.len() {
            std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut todo).unwrap();
        }
        ["De la entrevista", "Del artículo", "Libre"].map(|t| todo.contains(&format!("texto {t}")))
    };
    assert_eq!((lleva("literatura"), lleva("propios"), lleva("")), ([false, true, true], [true, false, true], [true, true, true]));
}

/// La misma frase dicha dos veces: cada recorte está donde se subrayó, y dos códigos coinciden si sus recortes se pisan.
#[test]
fn en_una_entrevista_cuenta_el_sitio_y_no_las_palabras() {
    let mut con = base();
    let texto = "E: ¿Está sola?\nP: Sí, sola. Voy al parque.\nE: ¿Y los domingos?\nP: Los domingos, con mi hijo. Sí, sola.";
    let doc = propios::guardar(&mut con, "Entrevista 9", texto, "").unwrap();
    let t = sitio::Texto::de(&con, doc).unwrap();
    let pon = |que: &str, vez: usize, codigo: i64| {
        let en: Vec<usize> = texto.match_indices(que).map(|(i, _)| texto[..i].chars().count()).collect();
        let s = (en[vez], en[vez] + que.chars().count());
        con.execute("INSERT INTO recortes(doc_id,texto,creado,desde,hasta) VALUES (?,?,0,?,?)", params![doc, que, s.0, s.1]).unwrap();
        poner(&con, con.last_insert_rowid(), &[codigo]).unwrap();
        s
    };
    let [a, b, c, d] = ["A", "B", "C", "D"].map(|n| nuevo(&con, n, None));
    pon("Sí, sola.", 0, a);
    let segunda = pon("Sí, sola.", 1, b);
    pon("con mi hijo. Sí, sola.", 0, c);
    pon("domingos, con mi hijo.", 0, d); // se pisa con el anterior sin caber en él
    let juntos = tabla(&con, "propios").unwrap().juntos;
    assert_eq!(juntos, [(b, c, 1), (c, d, 1)], "A dice lo mismo que B, pero en otro sitio");
    // lo subrayado antes de guardar el sitio se busca: la primera vez que sale
    con.execute("UPDATE recortes SET desde=NULL, hasta=NULL WHERE id IN (SELECT recorte_id FROM recorte_codigos WHERE codigo_id=?)", [a]).unwrap();
    assert_eq!(tabla(&con, "propios").unwrap().juntos, juntos);
    // y así sale a otro programa: la segunda, y con su punto
    let (xml, archivos) = abrir_refi(&con, "propios");
    let sel = regex::Regex::new(r#"startPosition="(\d+)" endPosition="(\d+)""#).unwrap();
    let salen: Vec<(usize, usize)> = sel.captures_iter(xml.split("name=\"Entrevista 9\"").nth(1).unwrap()).map(|c| (c[1].parse().unwrap(), c[2].parse().unwrap())).collect();
    assert_eq!(salen.len(), 4);
    assert!(salen[1] == segunda && salen.iter().all(|s| t.trozo(*s).ends_with('.')), "{salen:?}");
    assert!(archivos.iter().any(|x| x == texto));
}

/// El archivo REFI-QDA de un proyecto: su XML y sus textos.
fn abrir_refi(con: &Connection, ambito: &str) -> (String, Vec<String>) {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(refi::proyecto(con, "T", ambito).unwrap().bytes)).unwrap();
    let mut v: Vec<(String, String)> = (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            (f.name().to_string(), s)
        })
        .collect();
    let i = v.iter().position(|x| x.0 == "project.qde").unwrap();
    (v.remove(i).1, v.into_iter().map(|x| x.1).collect())
}

/// Todas las entrevistas, cada memo unido a lo suyo, e identificadores que no chocan con los de otro proyecto.
#[test]
fn el_refi_lleva_todas_las_entrevistas_y_a_que_va_cada_memo() {
    let mut con = base();
    let doc = propios::guardar(&mut con, "Sin codificar", "P: Aún no la leí.", "").unwrap();
    let a = nuevo(&con, "A", None);
    guardar_memo(&con, None, &Memo { titulo: "M".into(), texto: "x".into(), doc_id: Some(doc), codigo_id: Some(a), ..Default::default() }).unwrap();
    let (xml, archivos) = abrir_refi(&con, "propios");
    assert!(xml.contains("name=\"Sin codificar\"") && archivos.iter().any(|t| t == "P: Aún no la leí."), "{xml}");
    let memo = regex::Regex::new(r#"<Note guid="([^"]+)""#).unwrap().captures(&xml).unwrap()[1].to_string();
    let une = format!("<NoteRef targetGUID=\"{memo}\"/>");
    assert!(xml.contains(&format!("{une}</Code>")) && xml.contains(&format!("{une}</TextSource>")), "{xml}");
    assert!(!abrir_refi(&con, "literatura").0.contains("Sin codificar"));
    // el mismo proyecto da siempre los mismos; otro con los mismos números, no
    let ids = |xml: &str| regex::Regex::new(r#"guid="([^"]+)""#).unwrap().captures_iter(xml).map(|c| c[1].to_string()).collect::<BTreeSet<_>>();
    let otro = base();
    nuevo(&otro, "A", None);
    assert_eq!(ids(&xml), ids(&abrir_refi(&con, "propios").0));
    assert!(ids(&xml).is_disjoint(&ids(&abrir_refi(&otro, "").0)));
}

#[test]
fn al_unir_dos_codigos_no_se_pierde_lo_que_significaba() {
    let mut con = base();
    let ficha = |n: &str, d: &str| Ficha { nombre: n.into(), descripcion: d.into(), ..Default::default() };
    let v = [("Soledad", "Sentirse solo."), ("Aislamiento", "No ver a nadie."), ("Vacío", ""), ("Pena", "")].map(|(n, d)| guardar(&con, None, &ficha(n, d)).unwrap());
    unir(&mut con, v[1], v[0]).unwrap();
    unir(&mut con, v[2], v[0]).unwrap();
    unir(&mut con, v[0], v[3]).unwrap();
    assert_eq!(codigos(&con).unwrap()[0].descripcion, "Soledad: Sentirse solo.\nAislamiento: No ver a nadie.");
}
