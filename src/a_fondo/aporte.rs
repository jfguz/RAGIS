//! Lo que un artículo aporta a la pregunta, con sus frases y de qué parte de ella habla cada una.
use crate::biblioteca::Pasaje;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Literal {
    pub texto: String,
    pub pagina: Option<i64>,
    pub pasaje_id: i64,
    /// Cuenta lo que encontraron otros: conviene ir al original.
    pub segunda_mano: bool,
}

/// Lo que un artículo aporta a la pregunta.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct Aporte {
    /// Su número en el resumen.
    pub n: usize,
    pub doc_id: i64,
    pub cita: String,
    pub titulo: String,
    pub doi: String,
    /// En una frase; vacío si el juez no la confirmó: entonces solo valen sus palabras.
    pub dice: String,
    pub frases: Vec<Literal>,
    /// Habla del tema, pero no contesta: se enseña aparte y no entra en el resumen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cerca: bool,
    /// El de la primera frase, para guardarlo como fuente.
    #[serde(skip)]
    pub(super) pasaje: Option<Pasaje>,
    /// Lo que la pregunta da por hecho y no se encontró en él.
    #[serde(skip)]
    pub(super) sin_tratar: Vec<String>,
    /// Qué dice de cada parte de la pregunta.
    #[serde(skip)]
    pub(super) dichos: Vec<Dicho>,
}

/// Lo que un artículo dice de una parte: la frase que el juez confirmó o, si no la confirmó, las palabras del artículo.
#[derive(Debug, Clone, Default)]
pub(super) struct Dicho {
    pub(super) parte: usize,
    pub(super) texto: String,
    pub(super) literal: bool,
    /// De dónde sale: el pasaje y su frase.
    pub(super) pasaje: Option<Pasaje>,
    pub(super) apoyo: String,
}

impl Dicho {
    pub(super) fn de(parte: usize, a: &Aporte) -> Dicho {
        Dicho { parte, texto: a.dicho(), literal: a.dice.is_empty(), pasaje: a.pasaje.clone(), apoyo: a.frases.first().map(|f| f.texto.clone()).unwrap_or_default() }
    }
}

impl Aporte {
    pub(super) fn literales(&self) -> String {
        self.frases.iter().map(|f| f.texto.as_str()).collect::<Vec<_>>().join(" ")
    }
    pub(super) fn sumar(&mut self, otro: Aporte) {
        for f in otro.frases {
            if self.frases.iter().all(|x| x.texto != f.texto) {
                self.frases.push(f);
            }
        }
        if !otro.dice.is_empty() && !self.dice.contains(&otro.dice) {
            self.dice = format!("{} {}", self.dice, otro.dice).trim().to_string();
        }
        self.dichos.extend(otro.dichos);
        self.pasaje = self.pasaje.take().or(otro.pasaje);
    }
    /// Lo que dice o, si no se confirmó, sus palabras.
    pub(super) fn dicho(&self) -> String {
        if self.dice.is_empty() { self.literales() } else { self.dice.clone() }
    }
    /// Lo que se le da a leer a quien resume.
    pub(super) fn texto(&self) -> String {
        if self.dice.is_empty() { self.literales() } else { format!("{} {}", self.dice, self.literales()) }
    }
}
