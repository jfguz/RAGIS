//! Con qué modelos puede trabajar RAGIS: programas de este equipo o servicios por internet. De cada servicio, qué dice que
//! hace con lo que recibe, con la página de donde sale y la fecha en que se leyó.
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Formato {
    Ollama,
    /// `/chat/completions`: el de OpenAI, que usan casi todos los demás.
    OpenAi,
    Claude,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Proveedor {
    pub id: &'static str,
    pub nombre: &'static str,
    /// Dirección de partida. Vacía: la escribe la persona.
    pub url: &'static str,
    pub formato: Formato,
    /// Pensado para funcionar en este equipo. Que de verdad lo haga se mira en la dirección: `externo`.
    pub local: bool,
    pub pide_clave: bool,
    pub condiciones: &'static str,
    /// Páginas leídas para escribir las condiciones.
    pub paginas: &'static [&'static str],
}

/// Cuándo se leyeron las páginas de condiciones.
pub const LEIDAS: &str = "2026-12-23";

pub const PROVEEDORES: &[Proveedor] = &[
    Proveedor { id: "ollama", nombre: "Ollama", url: "http://127.0.0.1:11434", formato: Formato::Ollama, local: true, pide_clave: false, condiciones: "", paginas: &[] },
    Proveedor { id: "lmstudio", nombre: "LM Studio", url: "http://127.0.0.1:1234/v1", formato: Formato::OpenAi, local: true, pide_clave: false, condiciones: "", paginas: &[] },
    Proveedor { id: "local", nombre: "Otro programa de este equipo", url: "", formato: Formato::OpenAi, local: true, pide_clave: false, condiciones: "", paginas: &[] },
    Proveedor {
        id: "anthropic",
        nombre: "Claude (Anthropic)",
        url: "https://api.anthropic.com",
        formato: Formato::Claude,
        local: false,
        pide_clave: true,
        condiciones: "No entrena sus modelos con lo que se envía por la API, salvo que lo autorices. Borra lo enviado y lo respondido en 30 días como máximo, con excepciones: lo que marcan sus sistemas de seguridad lo guarda hasta 2 años.",
        paginas: &["https://privacy.claude.com/en/articles/7996868-is-my-data-used-for-model-training", "https://privacy.claude.com/en/articles/7996866-how-long-do-you-store-my-organization-s-data"],
    },
    Proveedor {
        id: "openai",
        nombre: "OpenAI",
        url: "https://api.openai.com/v1",
        formato: Formato::OpenAi,
        local: false,
        pide_clave: true,
        condiciones: "No entrena sus modelos con lo que se envía por la API, salvo que lo autorices. Guarda registros para vigilar abusos hasta 30 días.",
        paginas: &["https://developers.openai.com/api/docs/guides/your-data"],
    },
    Proveedor {
        id: "gemini",
        nombre: "Gemini (Google)",
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        formato: Formato::OpenAi,
        local: false,
        pide_clave: true,
        condiciones: "Con el uso gratuito, Google puede usar lo que envías para mejorar sus productos y puede haber personas que lo lean. Con el de pago dice que no lo usa para eso, y guarda registros durante un tiempo limitado.",
        paginas: &["https://ai.google.dev/gemini-api/terms"],
    },
    Proveedor {
        id: "openrouter",
        nombre: "OpenRouter",
        url: "https://openrouter.ai/api/v1",
        formato: Formato::OpenAi,
        local: false,
        pide_clave: true,
        condiciones: "Pasa cada petición a otra empresa, según el modelo. RAGIS le pide que solo use las que dicen no recoger datos. OpenRouter no guarda los textos salvo que lo actives en tu cuenta.",
        paginas: &["https://openrouter.ai/docs/guides/privacy/data-collection", "https://openrouter.ai/docs/features/provider-routing"],
    },
    Proveedor {
        id: "compatible",
        nombre: "Otro servicio por internet",
        url: "",
        formato: Formato::OpenAi,
        local: false,
        pide_clave: true,
        condiciones: "RAGIS no conoce las condiciones de este servicio. Léelas antes de enviarle nada: si entrena con lo que recibe, cuánto lo guarda y en qué país.",
        paginas: &[],
    },
];

pub fn de(id: &str) -> Option<&'static Proveedor> {
    PROVEEDORES.iter().find(|p| p.id == id)
}

/// Su nombre para leer; si no se conoce, lo que se anotó.
pub fn nombre(id: &str) -> &str {
    de(id).map_or(id, |p| p.nombre)
}

/// ¿La dirección es de este mismo equipo?
pub fn en_este_equipo(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    let Some(h) = u.host_str() else { return false };
    let h = h.trim_matches(['[', ']']);
    h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Modelos que Ollama enseña como suyos y que en realidad se ejecutan en sus servidores («gpt-oss:120b-cloud»).
pub fn de_la_nube(modelo: &str) -> bool {
    let m = modelo.to_lowercase();
    m.ends_with("-cloud") || m.ends_with(":cloud")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_sale_del_equipo() {
        assert!(en_este_equipo("http://127.0.0.1:11434") && en_este_equipo("http://localhost:1234/v1") && en_este_equipo("http://[::1]:8080"));
        // otro equipo de la red, un nombre parecido o algo que no se entiende: fuera
        assert!(!en_este_equipo("http://192.168.1.20:11434") && !en_este_equipo("https://localhost.ejemplo.org") && !en_este_equipo("http://127.0.0.1.ejemplo.org") && !en_este_equipo("nada"));
        assert!(!en_este_equipo("http://127.0.0.1@ejemplo.org/"));
        assert!(de_la_nube("gpt-oss:120b-cloud") && de_la_nube("glm-5:cloud") && !de_la_nube("qwen3.5:4b-mlx"));
        for p in PROVEEDORES {
            assert!(p.url.is_empty() || en_este_equipo(p.url) == p.local, "{}", p.id);
            assert_eq!(p.local, p.condiciones.is_empty(), "{}", p.id);
            assert!(p.local || p.url.is_empty() || !p.paginas.is_empty(), "{}: condiciones sin fuente", p.id);
        }
    }
}
