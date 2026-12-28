//! Qué análisis hay y qué pide cada uno. Lo que se pide se comprueba en `pedido`.
pub use super::pedido::{preparar, Pedido};
use super::Tipo;
use crate::util::{malo, Res};
use serde::Serialize;
use Tipo::{Nominal, Numerica, Ordinal};

#[derive(Serialize)]
pub struct Rol {
    pub id: &'static str,
    pub nombre: &'static str,
    pub ayuda: &'static str,
    pub tipos: &'static [Tipo],
    pub min: usize,
    pub max: usize,
}

#[derive(Serialize)]
pub struct Opcion {
    pub id: &'static str,
    pub nombre: &'static str,
    pub ayuda: &'static str,
    /// eleccion | numero | items (algunas de las variables elegidas) | modelo (factores con sus ítems) | ecuaciones (sintaxis de lavaan)
    /// | parcial (qué ítems quedan libres entre grupos)
    pub clase: &'static str,
    pub valores: &'static [(&'static str, &'static str)],
    pub omision: &'static str,
    /// Solo si otra opción vale esto: («para», ["varios_grupos"]).
    pub si: Option<(&'static str, &'static [&'static str])>,
}

#[derive(Serialize)]
pub struct Analisis {
    pub id: &'static str,
    pub grupo: &'static str,
    pub nombre: &'static str,
    pub para: &'static str,
    pub roles: &'static [Rol],
    pub opciones: &'static [Opcion],
    #[serde(skip)]
    pub piezas: &'static [&'static str],
}

pub const NUM: &[Tipo] = &[Numerica, Ordinal];
const CAT: &[Tipo] = &[Nominal, Ordinal];
pub const TODAS: &[Tipo] = &[Numerica, Ordinal, Nominal];

const fn rol(id: &'static str, nombre: &'static str, ayuda: &'static str, tipos: &'static [Tipo], min: usize, max: usize) -> Rol {
    Rol { id, nombre, ayuda, tipos, min, max }
}
const fn eleccion(id: &'static str, nombre: &'static str, ayuda: &'static str, valores: &'static [(&'static str, &'static str)]) -> Opcion {
    Opcion { id, nombre, ayuda, clase: "eleccion", valores, omision: valores[0].0, si: None }
}
const fn numero(id: &'static str, nombre: &'static str, ayuda: &'static str, omision: &'static str) -> Opcion {
    Opcion { id, nombre, ayuda, clase: "numero", valores: &[], omision, si: None }
}

const FACTORES: Opcion = Opcion { id: "modelo", nombre: "Factores", ayuda: "Ponle nombre a cada factor y marca sus ítems.", clase: "modelo", valores: &[], omision: "", si: None };
const ESTIMADOR: Opcion = eleccion("estimador", "Estimación", "La robusta (MLR) corrige los errores y el ji cuadrado cuando los datos no son normales.", &[("mlr", "Máxima verosimilitud robusta (MLR)"), ("ml", "Máxima verosimilitud")]);
const FIML: Opcion = eleccion("faltan", "Si faltan datos", "Con todos los datos supone que lo que falta depende solo de lo que sí se contestó.", &[("fuera", "Usar solo las filas completas"), ("fiml", "Usar todos los datos (FIML)")]);

const SI_IMPUTA: Option<(&str, &[&str])> = Some(("faltan", &["imputar"]));
const FALTAN: Opcion = eleccion("faltan", "Si faltan datos", "Imputar rellena cada hueco varias veces con valores posibles y une los resultados. Supone que lo que falta depende solo de lo que sí está en la tabla.", &[("fuera", "Usar solo las filas completas"), ("imputar", "Imputar varias veces y unir (Rubin)")]);
const AYUDAN: Opcion = Opcion { id: "ayudan", nombre: "Otras variables que ayudan a predecir los huecos", ayuda: "No entran en el resultado. Sirven las que se relacionan con lo que falta o con por qué falta.", clase: "variables", valores: &[], omision: "", si: SI_IMPUTA };
const NUMEROS: Opcion = Opcion { si: SI_IMPUTA, ..eleccion("numeros", "Cómo se rellenan los números", "Una persona parecida da siempre valores reales de la escala. La regresión va mejor si faltan sobre todo los valores altos o los bajos.", &[("pmm", "Con el valor de una persona parecida (pmm)"), ("norm", "Con una regresión y su azar (norm)")]) };
const CONJUNTO: Opcion = Opcion { id: "conjunto", nombre: "Quiénes van juntos", ayuda: "Clase, centro, familia… Dentro de un grupo las personas se parecen, y contarlas como sueltas exagera la seguridad. Sirve también con pocos grupos.", clase: "variable", valores: &[], omision: "", si: Some(("errores", &["cr2"])) };
const COPIAS: Opcion = Opcion { si: SI_IMPUTA, ..numero("copias", "Copias", "Al menos una por cada 1 % de filas con huecos.", "20") };
const VUELTAS: Opcion = Opcion { si: SI_IMPUTA, ..numero("vueltas", "Vueltas de cada copia", "Más, si el resultado avisa de que las copias no se han mezclado.", "10") };
const SEMILLA: Opcion = Opcion { si: SI_IMPUTA, ..numero("semilla", "Semilla", "Con la misma, sale siempre lo mismo.", "20260101") };

macro_rules! py {
    ($($n:literal),*) => { &[include_str!("py/comun.py"), $(include_str!(concat!("py/", $n, ".py"))),*] };
}

/// Lo que se ejecuta en vez de las piezas del análisis cuando se imputa.
pub const IMPUTADO: &[&str] = py!("disenio", "agrupados", "imputar", "unir");

pub static ANALISIS: &[Analisis] = &[
    Analisis {
        id: "describir",
        grupo: "Conocer los datos",
        nombre: "Describir variables",
        para: "Medias, medianas, frecuencias, datos que faltan y forma de cada variable. Empieza siempre por aquí.",
        roles: &[rol("vars", "Variables", "", TODAS, 1, 40)],
        opciones: &[FALTAN, AYUDAN, NUMEROS, COPIAS, VUELTAS, SEMILLA],
        piezas: py!("describir"),
    },
    Analisis {
        id: "porcentajes",
        grupo: "Conocer los datos",
        nombre: "Porcentajes con su margen",
        para: "Qué parte dio cada respuesta y entre qué valores estaría en la población. Intervalo de Wilson, con población finita y efecto del diseño.",
        roles: &[rol("vars", "Variables", "De categorías u ordinales.", CAT, 1, 30)],
        opciones: &[
            numero("poblacion", "Tamaño de la población", "Vacío, si es muy grande o no lo sabes.", ""),
            numero("diseno", "Efecto del diseño", "1 si cada persona se elige al azar por separado; más, si se eligen centros o aulas enteros (lo habitual, de 1,5 a 2).", "1"),
        ],
        piezas: py!("wilson", "porcentajes"),
    },
    Analisis {
        id: "perdidos",
        grupo: "Conocer los datos",
        nombre: "Datos que faltan",
        para: "Cuántos faltan y dónde, en qué combinaciones, y si quienes no contestaron se distinguen de los demás. Prueba de Little.",
        roles: &[rol("vars", "Variables", "Las que vas a usar juntas en un análisis.", TODAS, 2, 40)],
        opciones: &[],
        piezas: py!("perdidos"),
    },
    Analisis {
        id: "dos_grupos",
        grupo: "Comparar",
        nombre: "Comparar dos grupos",
        para: "¿Difieren dos grupos de personas distintas en una medida? t de Welch, Mann-Whitney y tamaño del efecto.",
        roles: &[rol("dependiente", "Lo que se mide", "", NUM, 1, 1), rol("grupo", "Los grupos", "Una variable con dos valores.", CAT, 1, 1)],
        opciones: &[FALTAN, AYUDAN, NUMEROS, COPIAS, VUELTAS, SEMILLA],
        piezas: py!("nocentral", "dos_grupos"),
    },
    Analisis {
        id: "pareado",
        grupo: "Comparar",
        nombre: "Comparar antes y después",
        para: "¿Cambia una medida en las mismas personas? t de muestras relacionadas y Wilcoxon.",
        roles: &[rol("vars", "Las dos medidas", "En orden: primero la de antes.", NUM, 2, 2)],
        opciones: &[],
        piezas: py!("nocentral", "pareado"),
    },
    Analisis {
        id: "varios_grupos",
        grupo: "Comparar",
        nombre: "Comparar tres grupos o más",
        para: "ANOVA de Welch, Kruskal-Wallis y las comparaciones de dos en dos, corregidas.",
        roles: &[rol("dependiente", "Lo que se mide", "", NUM, 1, 1), rol("grupo", "Los grupos", "Una variable con tres valores o más.", CAT, 1, 1)],
        opciones: &[],
        piezas: py!("varios_grupos"),
    },
    Analisis {
        id: "medidas_repetidas",
        grupo: "Comparar",
        nombre: "Comparar tres momentos o más",
        para: "¿Cambia una medida en las mismas personas a lo largo de varios momentos? F con Greenhouse-Geisser, Friedman y los cambios de dos en dos.",
        roles: &[rol("vars", "Las medidas", "Una columna por momento; van en el orden de la tabla.", NUM, 3, 12)],
        opciones: &[],
        piezas: py!("nocentral", "medidas_repetidas"),
    },
    Analisis {
        id: "ancova",
        grupo: "Comparar",
        nombre: "Comparar grupos descontando lo de antes",
        para: "¿Difieren los grupos después de algo, teniendo en cuenta cómo empezó cada persona? ANCOVA, con medias ajustadas.",
        roles: &[rol("dependiente", "La medida de después", "", NUM, 1, 1), rol("antes", "La medida de antes", "", NUM, 1, 1), rol("grupo", "Los grupos", "Una variable con dos valores o más.", CAT, 1, 1)],
        opciones: &[eleccion("errores", "Errores típicos", "", &[("hc3", "Robustos (HC3)"), ("clasico", "Clásicos")])],
        piezas: py!("ancova"),
    },
    Analisis {
        id: "correlaciones",
        grupo: "Relacionar",
        nombre: "Correlaciones",
        para: "Cuánto van juntas dos variables numéricas o más, con sus intervalos y la corrección por hacer varias.",
        roles: &[rol("vars", "Variables", "", NUM, 2, 20)],
        opciones: &[eleccion("metodo", "Método", "Spearman, si son ordinales o la relación no es una recta.", &[("pearson", "Pearson"), ("spearman", "Spearman")]), FALTAN, AYUDAN, NUMEROS, COPIAS, VUELTAS, SEMILLA],
        piezas: py!("correlaciones"),
    },
    Analisis {
        id: "tabla_cruzada",
        grupo: "Relacionar",
        nombre: "Tabla cruzada",
        para: "¿Están relacionadas dos variables de categorías? Ji cuadrado, V de Cramér y prueba exacta.",
        roles: &[rol("vars", "Las dos variables", "La primera va en las filas.", CAT, 2, 2)],
        opciones: &[],
        piezas: py!("tabla_cruzada"),
    },
    Analisis {
        id: "lineal",
        grupo: "Predecir y explicar",
        nombre: "Regresión lineal",
        para: "Qué variables se asocian con un resultado numérico, teniendo en cuenta las demás.",
        roles: &[rol("dependiente", "El resultado", "", NUM, 1, 1), rol("vars", "Predictores", "", TODAS, 1, 20)],
        opciones: &[eleccion("errores", "Errores típicos", "", &[("hc3", "Robustos (HC3)"), ("clasico", "Clásicos"), ("cr2", "Robustos por grupos (CR2)")]), CONJUNTO, FALTAN, AYUDAN, NUMEROS, COPIAS, VUELTAS, SEMILLA],
        piezas: py!("disenio", "agrupados", "lineal"),
    },
    Analisis {
        id: "logistica",
        grupo: "Predecir y explicar",
        nombre: "Regresión logística",
        para: "Qué variables se asocian con que algo pase o no pase.",
        roles: &[rol("dependiente", "El resultado", "Una variable con dos valores; se predice el segundo.", CAT, 1, 1), rol("vars", "Predictores", "", TODAS, 1, 20)],
        opciones: &[FALTAN, AYUDAN, NUMEROS, COPIAS, VUELTAS, SEMILLA],
        piezas: py!("disenio", "logistica"),
    },
    Analisis {
        id: "mediacion",
        grupo: "Predecir y explicar",
        nombre: "Mediación",
        para: "¿Pasa el efecto de una variable sobre otra a través de una tercera? Efecto indirecto por remuestreo.",
        roles: &[
            rol("independiente", "De dónde parte", "", NUM, 1, 1),
            rol("mediador", "Por dónde pasa", "", NUM, 1, 1),
            rol("dependiente", "Adónde llega", "", NUM, 1, 1),
            rol("vars", "Covariables", "Opcional: lo que quieres mantener constante.", TODAS, 0, 10),
        ],
        opciones: &[eleccion("remuestras", "Remuestras", "", &[("5000", "5 000"), ("1000", "1 000"), ("10000", "10 000")])],
        piezas: py!("disenio", "mediacion"),
    },
    Analisis {
        id: "moderacion",
        grupo: "Predecir y explicar",
        nombre: "Moderación",
        para: "¿La relación entre dos variables cambia según una tercera? Interacción, efectos en cada punto y región de Johnson-Neyman.",
        roles: &[
            rol("dependiente", "El resultado", "", NUM, 1, 1),
            rol("independiente", "Lo que se relaciona con él", "Un número, o una variable con dos valores.", TODAS, 1, 1),
            rol("moderador", "Lo que cambia esa relación", "El moderador: un número o unos grupos. Una ordinal cuenta como número.", TODAS, 1, 1),
            rol("vars", "Covariables", "Opcional: lo que quieres mantener constante.", TODAS, 0, 10),
        ],
        opciones: &[eleccion("errores", "Errores típicos", "", &[("hc3", "Robustos (HC3)"), ("clasico", "Clásicos")])],
        piezas: py!("disenio", "moderacion"),
    },
    Analisis {
        id: "ecuaciones",
        grupo: "Predecir y explicar",
        nombre: "Ecuaciones estructurales",
        para: "Factores y regresiones en un mismo modelo: qué lleva a qué, con efectos indirectos, índices de ajuste y el dibujo.",
        roles: &[],
        opciones: &[
            Opcion { id: "ecuaciones", nombre: "El modelo", ayuda: "Añade factores y flechas con los botones, o escríbelo con la sintaxis de lavaan.", clase: "ecuaciones", valores: &[], omision: "", si: None },
            ESTIMADOR,
            FIML,
            eleccion("remuestras", "Remuestras", "Para el intervalo de los efectos indirectos. Con muchas variables tarda unos minutos.", &[("1000", "1 000"), ("5000", "5 000"), ("0", "Ninguna")]),
        ],
        piezas: py!("factores", "estructural", "plano", "ecuaciones"),
    },
    Analisis {
        id: "fiabilidad",
        grupo: "Validar una escala",
        nombre: "Fiabilidad",
        para: "Consistencia interna de una escala: ω de McDonald, α de Cronbach y qué aporta cada ítem.",
        roles: &[rol("vars", "Ítems", "", NUM, 3, 100)],
        opciones: &[
            Opcion { id: "invertidos", nombre: "Ítems redactados al revés", ayuda: "", clase: "items", valores: &[], omision: "", si: None },
            numero("minimo", "Respuesta mínima", "Hace falta si hay ítems al revés.", ""),
            numero("maximo", "Respuesta máxima", "", ""),
        ],
        piezas: py!("factores", "fiabilidad"),
    },
    Analisis {
        id: "exploratorio",
        grupo: "Validar una escala",
        nombre: "Análisis factorial exploratorio",
        para: "Cuántos factores hay detrás de los ítems y qué ítems van con cada uno. Con análisis paralelo.",
        roles: &[rol("vars", "Ítems", "", NUM, 4, 100)],
        opciones: &[
            numero("factores", "Número de factores", "Vacío: los que sugiera el análisis paralelo.", ""),
            eleccion("rotacion", "Rotación", "Oblimin deja que los factores se relacionen, que es lo habitual.", &[("oblimin", "Oblimin"), ("varimax", "Varimax"), ("ninguna", "Ninguna")]),
            eleccion("extraccion", "Extracción", "", &[("ml", "Máxima verosimilitud"), ("ejes", "Ejes principales")]),
        ],
        piezas: py!("exploratorio"),
    },
    Analisis {
        id: "confirmatorio",
        grupo: "Validar una escala",
        nombre: "Análisis factorial confirmatorio",
        para: "¿Encajan los datos con la estructura que dice la teoría? Índices de ajuste, cargas y validez convergente.",
        roles: &[],
        opciones: &[FACTORES],
        piezas: py!("factores", "confirmatorio"),
    },
    Analisis {
        id: "invarianza",
        grupo: "Validar una escala",
        nombre: "Invarianza entre grupos",
        para: "¿Mide la escala lo mismo en todos los grupos? Configural, métrica, escalar y estricta, y qué se puede comparar en cada paso.",
        roles: &[rol("grupo", "Los grupos", "Una variable con dos valores o más.", CAT, 1, 1)],
        opciones: &[
            FACTORES,
            ESTIMADOR,
            FIML,
            Opcion { id: "parcial", nombre: "Invarianza parcial", ayuda: "Solo si ya sabes qué ítem cambia de sentido y por qué: lo que marques queda distinto en cada grupo.", clase: "parcial", valores: &[], omision: "", si: None },
        ],
        piezas: py!("factores", "estructural", "plano", "invarianza"),
    },
    Analisis {
        id: "potencia",
        grupo: "Planear el estudio",
        nombre: "Cuántas personas hacen falta",
        para: "Tamaño de la muestra según el efecto que quieres poder detectar. No necesita datos.",
        roles: &[],
        opciones: &[
            eleccion(
                "para",
                "Qué vas a hacer",
                "",
                &[("dos_grupos", "Comparar dos grupos (d)"), ("pareado", "Comparar antes y después (dz)"), ("varios_grupos", "Comparar tres grupos o más (f)"), ("correlacion", "Correlación (r)"), ("regresion", "Regresión lineal (f²)")],
            ),
            numero("efecto", "Tamaño del efecto", "Según Cohen, mediano: d y dz .5, f .25, r .3, f² .15. Mejor, el de estudios previos.", "0.5"),
            Opcion { id: "grupos", nombre: "Número de grupos o de predictores", ayuda: "", clase: "numero", valores: &[], omision: "3", si: Some(("para", &["varios_grupos", "regresion"])) },
            numero("alfa", "Nivel de significación", "", "0.05"),
            numero("perdida", "Abandono que esperas (%)", "", "0"),
        ],
        piezas: py!("nocentral", "potencia"),
    },
    Analisis {
        id: "precision",
        grupo: "Planear el estudio",
        nombre: "Precisión de una encuesta",
        para: "Cuántas respuestas necesitas para un margen de error, o qué margen tiene un porcentaje que ya tienes. No necesita datos.",
        roles: &[],
        opciones: &[
            eleccion("para", "Qué quieres saber", "", &[("porcentaje", "Cuántas respuestas para estimar un porcentaje"), ("media", "Cuántas respuestas para estimar una media"), ("ya_hecha", "Qué margen tiene un porcentaje que ya tengo")]),
            Opcion { id: "margen", nombre: "Margen de error (±)", ayuda: "En puntos, si es un porcentaje; en las unidades de la escala, si es una media.", clase: "numero", valores: &[], omision: "5", si: Some(("para", &["porcentaje", "media"])) },
            Opcion { id: "esperado", nombre: "Porcentaje que esperas", ayuda: "Si no lo sabes, 50: es el caso que más respuestas pide.", clase: "numero", valores: &[], omision: "50", si: Some(("para", &["porcentaje"])) },
            Opcion { id: "dispersion", nombre: "Desviación típica que esperas", ayuda: "La de un estudio parecido o la de una prueba previa.", clase: "numero", valores: &[], omision: "", si: Some(("para", &["media"])) },
            Opcion { id: "n", nombre: "Cuántas personas contestaron", ayuda: "", clase: "numero", valores: &[], omision: "", si: Some(("para", &["ya_hecha"])) },
            Opcion { id: "dijeron", nombre: "Cuántas dieron esa respuesta", ayuda: "", clase: "numero", valores: &[], omision: "", si: Some(("para", &["ya_hecha"])) },
            numero("poblacion", "Tamaño de la población", "Vacío, si es muy grande o no lo sabes.", ""),
            numero("diseno", "Efecto del diseño", "1 si cada persona se elige al azar por separado; más, si se eligen centros o aulas enteros (lo habitual, de 1,5 a 2).", "1"),
            Opcion { id: "perdida", nombre: "Personas que no contestarán (%)", ayuda: "", clase: "numero", valores: &[], omision: "0", si: Some(("para", &["porcentaje", "media"])) },
        ],
        piezas: py!("wilson", "precision"),
    },
];

pub fn analisis(id: &str) -> Res<&'static Analisis> {
    ANALISIS.iter().find(|a| a.id == id).ok_or_else(|| malo("Ese análisis no existe."))
}
