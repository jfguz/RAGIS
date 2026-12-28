//! Vectores dentro del programa: ejecuta `bge-m3` en la GPU del Mac (Metal) con los mismos pesos que ya descargó
//! Ollama, sin pasar por Ollama. Así el modelo que redacta no tiene que salir de memoria en cada pregunta: en un
//! equipo de 16 GB esa alternancia costaba entre 4 y 15 segundos. Los vectores son los mismos (coseno 0,9999 con los
//! de Ollama), de modo que los ya calculados siguen valiendo.
//!
//! En otros sistemas, o si el archivo del modelo no está, los calcula Ollama como siempre.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Dónde está el archivo GGUF de cada modelo de vectores (lo dice `ollama show`) y qué archivo lo recuerda entre
/// arranques, para poder buscar también con Ollama cerrado.
static RUTAS: Mutex<Option<(String, Option<PathBuf>)>> = Mutex::new(None);
static MEMORIA: OnceLock<PathBuf> = OnceLock::new();

pub fn recordar_en(archivo: PathBuf) {
    let _ = MEMORIA.set(archivo);
}

/// ¿Se pueden calcular aquí? `RAGIS_VECTORES=ollama` lo desactiva.
pub fn disponible() -> bool {
    cfg!(target_os = "macos") && std::env::var("RAGIS_VECTORES").map(|v| v != "ollama").unwrap_or(true)
}

/// Ruta del GGUF de `modelo`, preguntando a Ollama la primera vez.
async fn ruta_de(cliente: &reqwest::Client, url: &str, modelo: &str) -> Option<PathBuf> {
    let clave = format!("{url}|{modelo}");
    if let Some((m, r)) = RUTAS.lock().ok()?.clone() {
        if m == clave {
            return r;
        }
    }
    let preguntar = async {
        let r = cliente.post(format!("{url}/api/show")).json(&serde_json::json!({"model": modelo})).timeout(std::time::Duration::from_secs(5)).send().await.ok()?;
        let v: serde_json::Value = r.json().await.ok()?;
        if v["model_info"]["general.architecture"] != "bert" || v["model_info"]["tokenizer.ggml.model"] != "t5" {
            return Some(None); // otro tipo de modelo: lo calcula Ollama
        }
        let ruta = v["modelfile"].as_str()?.lines().find_map(|l| l.strip_prefix("FROM /").map(|r| PathBuf::from(format!("/{}", r.trim()))))?;
        Some(Some(ruta).filter(|r| r.is_file()))
    };
    let encontrada = match preguntar.await {
        Some(r) => {
            if let (Some(r), Some(m)) = (&r, MEMORIA.get()) {
                let _ = std::fs::write(m, serde_json::json!({"modelo": modelo, "ruta": r}).to_string());
            }
            r
        }
        // Ollama no responde: la que se usó la última vez. No se guarda en RUTAS si tampoco la hay, para volver a probar
        None => {
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(MEMORIA.get()?).ok()?).ok()?;
            let r = PathBuf::from(v["ruta"].as_str()?);
            if v["modelo"] != modelo || !r.is_file() {
                return None;
            }
            Some(r)
        }
    };
    *RUTAS.lock().ok()? = Some((clave, encontrada.clone()));
    encontrada
}

/// Vectores normalizados de `textos`, o `None` si aquí no se pueden calcular (y entonces los calcula Ollama).
pub async fn calcular(cliente: &reqwest::Client, url: &str, modelo: &str, textos: &[String]) -> Option<Result<Vec<Vec<f32>>, String>> {
    if !disponible() {
        return None;
    }
    let ruta = ruta_de(cliente, url, modelo).await?;
    let mut sal = Vec::with_capacity(textos.len());
    // de cuatro en cuatro: una pregunta se intercala con los lotes del segundo plano y no espera a que acaben
    for trozo in textos.chunks(4) {
        match pedir(&ruta, trozo.to_vec()).await {
            Ok(v) => sal.extend(v),
            Err(e) => {
                crate::util::log("AVISO", &format!("Vectores en el programa: {e}; se usa Ollama"));
                if let Ok(mut g) = RUTAS.lock() {
                    *g = Some((format!("{url}|{modelo}"), None));
                }
                return None;
            }
        }
    }
    Some(Ok(sal))
}

type Respuesta = tokio::sync::oneshot::Sender<Result<Vec<Vec<f32>>, String>>;
type Encargo = (PathBuf, Vec<String>, Respuesta);

/// Un solo hilo tiene el modelo y atiende los encargos por orden; lo suelta tras media hora sin usarse.
async fn pedir(ruta: &Path, textos: Vec<String>) -> Result<Vec<Vec<f32>>, String> {
    static COLA: OnceLock<std::sync::mpsc::Sender<Encargo>> = OnceLock::new();
    let cola = COLA.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Encargo>();
        std::thread::Builder::new().name("vectores".into()).spawn(move || atender(rx)).expect("hilo de vectores");
        tx
    });
    let (tx, rx) = tokio::sync::oneshot::channel();
    cola.send((ruta.to_path_buf(), textos, tx)).map_err(|_| "el hilo de vectores se cerró".to_string())?;
    rx.await.map_err(|_| "el hilo de vectores no respondió".to_string())?
}

#[cfg(not(target_os = "macos"))]
fn atender(rx: std::sync::mpsc::Receiver<Encargo>) {
    for (_, _, tx) in rx {
        let _ = tx.send(Err("solo disponible en macOS".into()));
    }
}

#[cfg(target_os = "macos")]
fn atender(rx: std::sync::mpsc::Receiver<Encargo>) {
    use std::sync::mpsc::RecvTimeoutError;
    const OCIO: std::time::Duration = std::time::Duration::from_secs(1800);
    let mut motor: Option<(PathBuf, metal::Motor)> = None;
    loop {
        let (ruta, textos, tx) = match rx.recv_timeout(OCIO) {
            Ok(e) => e,
            Err(RecvTimeoutError::Timeout) => {
                motor = None;
                match rx.recv() {
                    Ok(e) => e,
                    Err(_) => return,
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if tx.is_closed() {
            continue;
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if motor.as_ref().is_none_or(|(r, _)| *r != ruta) {
                motor = Some((ruta.clone(), metal::Motor::abrir(&ruta)?));
            }
            let (_, m) = motor.as_ref().ok_or("sin modelo")?;
            textos.iter().map(|t| m.vector(t)).collect::<Result<Vec<_>, String>>()
        }))
        .unwrap_or_else(|_| Err("fallo interno al calcular".into()));
        if r.is_err() {
            motor = None;
        }
        let _ = tx.send(r);
    }
}

/// El codificador XLM-RoBERTa de bge-m3, leído del GGUF: 24 capas, 1 024 dimensiones, primer símbolo como resumen.
#[cfg(target_os = "macos")]
mod metal {
    use candle_core::quantized::gguf_file::{Content, Value};
    use candle_core::{DType, Device, Result as R, Tensor};
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Mutex;
    use tokenizers::{models::unigram::Unigram, normalizers::Precompiled, pre_tokenizers::metaspace::{Metaspace, PrependScheme}, Tokenizer};

    const INICIO: u32 = 0;
    const FIN: u32 = 2;
    const DESCONOCIDO: usize = 3;

    struct Lineal {
        pesos: Tensor,
        sesgo: Tensor,
    }

    impl Lineal {
        fn pasar(&self, x: &Tensor) -> R<Tensor> {
            x.matmul(&self.pesos)?.broadcast_add(&self.sesgo)
        }
    }

    struct Capa {
        q: Lineal,
        k: Lineal,
        v: Lineal,
        salida: Lineal,
        norma_atencion: candle_nn::LayerNorm,
        sube: Lineal,
        baja: Lineal,
        norma: candle_nn::LayerNorm,
    }

    pub struct Motor {
        simbolos: Tokenizer,
        /// La tabla de palabras (250 002 × 1 024) se lee del disco fila a fila: cargarla entera ocuparía 512 MB.
        tabla: Mutex<std::fs::File>,
        tabla_inicio: u64,
        posiciones: Tensor,
        tipo: Tensor,
        norma: candle_nn::LayerNorm,
        capas: Vec<Capa>,
        dim: usize,
        cabezas: usize,
        maximo: usize,
        gpu: Device,
    }

    fn texto(e: impl std::fmt::Display) -> String {
        e.to_string()
    }

    impl Motor {
        pub fn abrir(ruta: &std::path::Path) -> Result<Motor, String> {
            let mut f = std::fs::File::open(ruta).map_err(texto)?;
            let g = Content::read(&mut f).map_err(texto)?;
            let entero = |k: &str| g.metadata.get(k).and_then(|v| v.to_u32().ok()).map(|x| x as usize).ok_or(format!("falta «{k}»"));
            let (n_capas, dim, cabezas, maximo) = (entero("bert.block_count")?, entero("bert.embedding_length")?, entero("bert.attention.head_count")?, entero("bert.context_length")?);
            if entero("bert.pooling_type")? != 2 {
                return Err("el modelo no resume con el primer símbolo".into());
            }
            let eps = g.metadata.get("bert.attention.layer_norm_epsilon").and_then(|v| v.to_f32().ok()).unwrap_or(1e-5) as f64;
            let simbolos = simbolos(&g)?;
            let t = g.tensor_infos.get("token_embd.weight").ok_or("falta la tabla de palabras")?;
            if t.ggml_dtype != candle_core::quantized::GgmlDType::F16 {
                return Err("la tabla de palabras no está en F16".into());
            }
            let tabla_inicio = g.tensor_data_offset + t.offset;
            let gpu = Device::new_metal(0).map_err(texto)?;
            let mut tensor = |n: &str| -> R<Tensor> { g.tensor(&mut f, n, &Device::Cpu)?.dequantize(&Device::Cpu)?.to_dtype(DType::F16)?.to_device(&gpu) };
            let mut cargar = || -> R<(Tensor, Tensor, candle_nn::LayerNorm, Vec<Capa>)> {
                let mut capas = Vec::with_capacity(n_capas);
                for i in 0..n_capas {
                    let mut lineal = |n: &str| -> R<Lineal> {
                        Ok(Lineal { pesos: tensor(&format!("blk.{i}.{n}.weight"))?.t()?.contiguous()?, sesgo: tensor(&format!("blk.{i}.{n}.bias"))? })
                    };
                    let (q, k, v, salida, sube, baja) = (lineal("attn_q")?, lineal("attn_k")?, lineal("attn_v")?, lineal("attn_output")?, lineal("ffn_up")?, lineal("ffn_down")?);
                    let mut norma = |n: &str| -> R<candle_nn::LayerNorm> { Ok(candle_nn::LayerNorm::new(tensor(&format!("blk.{i}.{n}.weight"))?, tensor(&format!("blk.{i}.{n}.bias"))?, eps)) };
                    capas.push(Capa { norma_atencion: norma("attn_output_norm")?, norma: norma("layer_output_norm")?, q, k, v, salida, sube, baja });
                }
                Ok((
                    tensor("position_embd.weight")?,
                    tensor("token_types.weight")?.flatten_all()?.narrow(0, 0, dim)?,
                    candle_nn::LayerNorm::new(tensor("token_embd_norm.weight")?, tensor("token_embd_norm.bias")?, eps),
                    capas,
                ))
            };
            let (posiciones, tipo, norma, capas) = cargar().map_err(texto)?;
            let tabla = Mutex::new(std::fs::File::open(ruta).map_err(texto)?);
            Ok(Motor { simbolos, tabla, tabla_inicio, posiciones, tipo, norma, capas, dim, cabezas, maximo, gpu })
        }

        pub fn vector(&self, t: &str) -> Result<Vec<f32>, String> {
            let limpio = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let codigo = self.simbolos.encode(limpio.as_str(), false).map_err(texto)?;
            let mut ids = vec![INICIO];
            ids.extend(codigo.get_ids().iter().take(self.maximo - 2));
            ids.push(FIN);
            objc_piscina(|| self.codificar(&ids)).map_err(texto)
        }

        fn filas(&self, ids: &[u32]) -> std::io::Result<Vec<half::f16>> {
            let ancho = self.dim * 2;
            let mut sal = Vec::with_capacity(ids.len() * self.dim);
            let mut b = vec![0u8; ancho];
            let mut f = self.tabla.lock().map_err(|_| std::io::Error::other("tabla bloqueada"))?;
            for id in ids {
                f.seek(SeekFrom::Start(self.tabla_inicio + *id as u64 * ancho as u64))?;
                f.read_exact(&mut b)?;
                sal.extend(b.as_chunks::<2>().0.iter().map(|x| half::f16::from_le_bytes(*x)));
            }
            Ok(sal)
        }

        fn codificar(&self, ids: &[u32]) -> R<Vec<f32>> {
            use candle_nn::Module;
            let (n, d, c) = (ids.len(), self.dim, self.cabezas);
            let palabras = Tensor::from_vec(self.filas(ids)?, (n, d), &self.gpu)?;
            let mut h = self.norma.forward(&palabras.add(&self.posiciones.narrow(0, 0, n)?)?.broadcast_add(&self.tipo)?)?;
            let en_cabezas = |x: Tensor| -> R<Tensor> { x.reshape((1, n, c, d / c))?.transpose(1, 2)?.contiguous() };
            for capa in &self.capas {
                let (q, k, v) = (en_cabezas(capa.q.pasar(&h)?)?, en_cabezas(capa.k.pasar(&h)?)?, en_cabezas(capa.v.pasar(&h)?)?);
                let a = candle_nn::ops::sdpa(&q, &k, &v, None, false, 1.0 / ((d / c) as f32).sqrt(), 1.0)?;
                let a = capa.salida.pasar(&a.transpose(1, 2)?.reshape((n, d))?)?;
                h = capa.norma_atencion.forward(&(h + a)?)?;
                let g = capa.baja.pasar(&capa.sube.pasar(&h)?.gelu_erf()?)?;
                h = capa.norma.forward(&(h + g)?)?;
            }
            let mut v = h.get(0)?.to_dtype(DType::F32)?.to_vec1::<f32>()?;
            crate::busqueda::normalizar(&mut v);
            Ok(v)
        }
    }

    /// Metal deja objetos temporales que solo se liberan al cerrar una «piscina»: sin ella, la memoria crece sin parar.
    fn objc_piscina<T>(f: impl FnOnce() -> T) -> T {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// El separador de palabras de XLM-RoBERTa, con las piezas y la tabla de normalización que trae el propio GGUF.
    fn simbolos(g: &Content) -> Result<Tokenizer, String> {
        let lista = |k: &str| g.metadata.get(k).and_then(|v| v.to_vec().ok()).ok_or(format!("falta «{k}»"));
        let piezas = lista("tokenizer.ggml.tokens")?
            .iter()
            .zip(lista("tokenizer.ggml.scores")?)
            .map(|(t, p)| Ok((t.to_string().map_err(texto)?.clone(), p.to_f32().map_err(texto)? as f64)))
            .collect::<Result<Vec<_>, String>>()?;
        let tabla: Vec<u8> = lista("tokenizer.ggml.precompiled_charsmap")?
            .iter()
            .filter_map(|x| match x {
                Value::U8(b) => Some(*b),
                Value::I8(b) => Some(*b as u8),
                _ => None,
            })
            .collect();
        let mut t = Tokenizer::new(Unigram::from(piezas, Some(DESCONOCIDO), false).map_err(texto)?);
        t.with_normalizer(Some(Precompiled::from(&tabla).map_err(|e| format!("tabla de normalización: {e:?}"))?)).map_err(texto)?;
        t.with_pre_tokenizer(Some(Metaspace::new('▁', PrependScheme::Always, true)));
        Ok(t)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod pruebas {
    /// Con Ollama y bge-m3 en el equipo: los vectores de dentro son los de Ollama. `RAGIS_PRUEBAS_OLLAMA=1`.
    #[tokio::test]
    async fn iguales_a_los_de_ollama() {
        if std::env::var("RAGIS_PRUEBAS_OLLAMA").is_err() {
            return;
        }
        let textos: Vec<String> = ["¿Qué relación hay entre sentido de vida y depresión?", "The MLQ — α = .87; χ²(34) = 12,5", "  espacios  \n dobles"].map(String::from).to_vec();
        let c = reqwest::Client::new();
        let dentro = super::calcular(&c, "http://127.0.0.1:11434", "bge-m3:latest", &textos).await.expect("modelo instalado").unwrap();
        let v: serde_json::Value = c.post("http://127.0.0.1:11434/api/embed").json(&serde_json::json!({"model": "bge-m3:latest", "input": textos})).send().await.unwrap().json().await.unwrap();
        for (a, b) in dentro.iter().zip(v["embeddings"].as_array().unwrap()) {
            let mut b: Vec<f32> = b.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
            crate::busqueda::normalizar(&mut b);
            let coseno: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
            assert!(coseno > 0.999, "{coseno}");
        }
    }
}
