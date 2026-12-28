//! Configuración en datos/config.json (se guarda de forma atómica).
use serde::{Deserialize, Serialize};
use crate::ia::{proveedores, Destino};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub puerto: u16,
    /// Idioma de la interfaz para quien aún no ha elegido otro en su navegador: `es`, `en` o vacío (el del navegador).
    pub idioma: String,
    /// La hoja de los documentos que se bajan: vacío = A4, «carta» = carta.
    pub papel: String,
    pub ollama: String,
    pub modelo_chat: String,
    pub modelo_vectores: String,
    /// Pasajes que recibe el modelo al responder.
    pub pasajes_contexto: usize,
    /// Parecido mínimo (coseno) para que un pasaje entre solo por significado.
    pub similitud_minima: f32,
    /// Si ningún pasaje se parece al menos esto a la pregunta, no está en la biblioteca y no se llama al modelo.
    pub parecido_ajeno: f32,
    pub respaldo_cada_horas: u64,
    pub respaldo_retener: usize,
    /// Segunda carpeta (otro disco) donde repetir cada copia. Vacío = no se repite.
    pub respaldo_carpeta: String,
    /// La carpeta de Obsidian donde se escriben las notas (dentro, en «RAGIS»). Vacía: solo en zip.
    pub obsidian_carpeta: String,
    /// Nombres de host adicionales aceptados (p. ej. el de un túnel). Por omisión solo 127.0.0.1 y localhost.
    pub hosts_extra: Vec<String>,
    /// Generar los vectores con el título y la sección delante del texto del pasaje.
    pub contexto_en_vectores: bool,
    /// Bases de literatura que se consultan por omisión (identificadores: openalex, crossref, pubmed, europepmc, doaj, arxiv).
    pub fuentes_activas: Vec<String>,
    /// Claves del usuario. Nunca salen por la API (solo «configurada» y los 4 últimos caracteres) ni se registran.
    pub openalex_clave: String,
    pub ncbi_clave: String,
    pub scopus_clave: String,
    pub scopus_institucion_clave: String,
    pub wos_clave: String,
    /// La de la API de Zotero. Vacía: no se habla con Zotero.
    pub zotero_clave: String,
    /// La dirección con la que la biblioteca de su universidad da acceso (proxy u OpenURL). Vacía = no hay.
    pub biblioteca_acceso: String,
    /// Correo de contacto para Crossref, PubMed y Unpaywall (solo se envía a esos servicios). Vacío = no se envía.
    pub correo_contacto: String,
    /// Idiomas de la literatura (es, pt, en…). Vacío = todos.
    pub idiomas_literatura: Vec<String>,
    /// Quién responde: `ollama` (en este equipo) o uno de `ia::proveedores`.
    pub ia_proveedor: String,
    /// La dirección, cuando la escribe la persona (por proveedor), y el modelo elegido en cada uno.
    pub ia_direcciones: BTreeMap<String, String>,
    pub ia_modelos: BTreeMap<String, String>,
    /// Claves de cada servicio. Como las demás: ni salen por la API ni se registran.
    pub ia_claves: BTreeMap<String, String>,
    /// Destinos a los que la persona aceptó enviar texto, con la fecha. La llave es `destino_aceptable`.
    pub ia_aceptados: BTreeMap<String, i64>,
    /// Modo sin red: no se consulta ninguna base externa (literatura, DOI, PDF abiertos). Solo la biblioteca local y Ollama.
    pub modo_sin_red: bool,
}

impl Config {
    /// Clave con la que se guardan los vectores: cambia si cambia el modelo o lo que se vectoriza.
    pub fn clave_vectores(&self) -> String {
        if self.contexto_en_vectores {
            format!("{}+contexto", self.modelo_vectores)
        } else {
            self.modelo_vectores.clone()
        }
    }
}

impl Config {
    /// A quién se le pide lo que redacta y comprueba, y con qué modelo.
    pub fn destino(&self) -> (Destino, String) {
        let p = proveedores::de(&self.ia_proveedor).unwrap_or(&proveedores::PROVEEDORES[0]);
        let de = |m: &BTreeMap<String, String>| m.get(p.id).map(|x| x.trim().to_string()).unwrap_or_default();
        let (modelo, url) = if p.id == "ollama" { (self.modelo_chat.clone(), self.ollama.clone()) } else { (de(&self.ia_modelos), Some(de(&self.ia_direcciones)).filter(|x| !x.is_empty()).unwrap_or(p.url.into())) };
        let externo = !proveedores::en_este_equipo(&url) || (p.id == "ollama" && proveedores::de_la_nube(&modelo));
        (Destino { id: p.id.into(), formato: p.formato, url: url.trim_end_matches('/').into(), clave: de(&self.ia_claves), externo }, modelo)
    }
}

/// Se acepta un servicio en una dirección: si cambia cualquiera de los dos, se vuelve a preguntar.
pub fn destino_aceptable(d: &Destino) -> String {
    format!("{} {}", d.id, d.url)
}

impl Default for Config {
    fn default() -> Self {
        Config {
            puerto: 19991,
            ollama: "http://127.0.0.1:11434".into(),
            // la variante MLX solo corre en Apple Silicon
            modelo_chat: if cfg!(all(target_os = "macos", target_arch = "aarch64")) { "qwen3.5:4b-mlx" } else { "qwen3.5:4b" }.into(),
            modelo_vectores: "bge-m3:latest".into(),
            pasajes_contexto: 6,
            similitud_minima: 0.30,
            parecido_ajeno: 0.45,
            respaldo_cada_horas: 24,
            respaldo_retener: 7,
            idioma: String::new(),
            papel: String::new(),
            respaldo_carpeta: String::new(),
            obsidian_carpeta: String::new(),
            hosts_extra: Vec::new(),
            contexto_en_vectores: true,
            fuentes_activas: FUENTES.iter().map(|s| s.to_string()).collect(),
            openalex_clave: String::new(),
            ncbi_clave: String::new(),
            scopus_clave: String::new(),
            zotero_clave: String::new(),
            scopus_institucion_clave: String::new(),
            wos_clave: String::new(),
            biblioteca_acceso: String::new(),
            correo_contacto: String::new(),
            idiomas_literatura: Vec::new(),
            ia_proveedor: "ollama".into(),
            ia_direcciones: BTreeMap::new(),
            ia_modelos: BTreeMap::new(),
            ia_claves: BTreeMap::new(),
            ia_aceptados: BTreeMap::new(),
            modo_sin_red: false,
        }
    }
}

/// Los idiomas de la interfaz; vacío = el del navegador.
pub fn idioma_valido(i: &str) -> bool {
    matches!(i, "" | "es" | "en")
}

/// Tres bases bastan por omisión: encuentran lo mismo que las seis (medido, ver VALIDACION.md) y responden antes.
const FUENTES: [&str; 3] = ["openalex", "crossref", "pubmed"];
/// Las que venían por omisión hasta 0.3: quien no las cambió pasa a las nuevas.
const FUENTES_0_3: [&str; 6] = ["openalex", "crossref", "pubmed", "europepmc", "doaj", "arxiv"];

/// Ajustes de versiones anteriores: bases retiradas y lista por omisión antigua.
fn poner_al_dia(mut c: Config) -> Config {
    if c.fuentes_activas == FUENTES_0_3 {
        c.fuentes_activas = Config::default().fuentes_activas;
    }
    c.fuentes_activas.retain(|f| crate::literatura::Fuente::desde_id(f).is_some());
    if c.fuentes_activas.is_empty() {
        c.fuentes_activas = Config::default().fuentes_activas;
    }
    c
}

/// Los ajustes de otra carpeta, sin crearlos si no están.
pub fn leer_si_hay(datos: &Path) -> Option<Config> {
    serde_json::from_str(&std::fs::read_to_string(datos.join("config.json")).ok()?).ok().map(poner_al_dia)
}

/// Los de esta carpeta, o los de fábrica si aún no hay archivo. Uno que no se entiende no se pisa ni se da por vacío: puede llevar las claves
/// de la persona, y con los de fábrica se quitaría el modo sin red sin decirlo.
pub fn leer_o_nada(datos: &Path) -> Result<Config, String> {
    let ruta = datos.join("config.json");
    match std::fs::read_to_string(&ruta) {
        // solo la línea: el error entero podría enseñar una clave
        Ok(t) => serde_json::from_str(&t).map(poner_al_dia).map_err(|e| format!("{} no se entiende (línea {}). Corrígelo o apártalo antes de seguir: no se ha cambiado nada.", ruta.display(), e.line())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("No se pudo leer {}: {e}", ruta.display())),
    }
}

/// Lo mismo, y deja escrito el archivo si no estaba.
pub fn leer(datos: &Path) -> Result<Config, String> {
    let c = leer_o_nada(datos)?;
    if !datos.join("config.json").exists() {
        let _ = guardar(datos, &c);
    }
    Ok(c)
}

pub fn guardar(datos: &Path, c: &Config) -> std::io::Result<()> {
    let ruta = datos.join("config.json");
    escribir_atomico(&ruta, serde_json::to_string_pretty(c).unwrap_or_default().as_bytes())?;
    // puede llevar claves: solo la lee la persona dueña de la cuenta
    #[cfg(unix)]
    std::fs::set_permissions(&ruta, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

/// Temporal con nombre único y renombrado: dos guardados a la vez no se pisan ni dejan un archivo a medias.
pub fn escribir_atomico(destino: &Path, datos: &[u8]) -> std::io::Result<()> {
    let tmp = destino.with_extension(format!("tmp-{}", crate::util::unico()));
    let r = std::fs::write(&tmp, datos).and_then(|_| std::fs::rename(&tmp, destino));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_config_de_versiones_anteriores() {
        let viejo = r#"{"ollama": "http://127.0.0.1:11434", "modelo_chat": "qwen3.5:4b-mlx", "modelo_vectores": "bge-m3:latest", "puerto": 19991, "exigir_login": true}"#;
        let c: Config = serde_json::from_str(viejo).unwrap();
        assert_eq!(c.puerto, 19991);
        assert_eq!(c.fuentes_activas, FUENTES);
        // la lista por omisión de 0.3 pasa a la nueva; una elegida por la persona se respeta, sin las bases retiradas
        let con = |f: &[&str]| poner_al_dia(Config { fuentes_activas: f.iter().map(|x| x.to_string()).collect(), ..Default::default() }).fuentes_activas;
        assert_eq!(con(&FUENTES_0_3), FUENTES);
        assert_eq!(con(&["pubmed", "semanticscholar", "doaj", "datacite"]), ["pubmed", "doaj"]);
        assert_eq!(con(&["semanticscholar"]), FUENTES);
        assert!(c.openalex_clave.is_empty() && c.correo_contacto.is_empty() && c.idiomas_literatura.is_empty());
        // ida y vuelta: lo nuevo se guarda y se vuelve a leer
        let mut n = c.clone();
        n.openalex_clave = "abc".into();
        let t = serde_json::to_string(&n).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&t).unwrap().openalex_clave, "abc");
    }

    #[test]
    fn un_config_danado_se_dice_y_no_se_pisa() {
        let d = std::env::temp_dir().join(format!("rr-config-{}", crate::util::unico()));
        std::fs::create_dir_all(&d).unwrap();
        // sin archivo se crea con los de fábrica
        assert!(leer(&d).unwrap().puerto == 19991 && d.join("config.json").is_file());
        for roto in ["{ \"openalex_clave\": \"secreta\", ", "{\n\"puerto\": \"secreta\"}", ""] {
            std::fs::write(d.join("config.json"), roto).unwrap();
            let e = leer(&d).err().unwrap();
            assert!(e.contains("config.json no se entiende") && !e.contains("secreta"), "{e}");
            assert_eq!(std::fs::read_to_string(d.join("config.json")).unwrap(), roto);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
