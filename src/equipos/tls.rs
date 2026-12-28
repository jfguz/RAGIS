//! HTTPS propio, con el certificado de la institución. Quien ya tenga un proxy con HTTPS (Caddy, nginx) no lo necesita.
use axum::serve::Listener;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Semaphore};
use tokio_rustls::rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use tokio_rustls::rustls::{crypto::ring, ServerConfig};
use tokio_rustls::{server::TlsStream, TlsAcceptor};

pub struct ConTls {
    llegan: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
}

pub fn configurar(certificado: &Path, llave: &Path) -> Result<Arc<ServerConfig>, String> {
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(certificado).and_then(|i| i.collect()).map_err(|e| format!("No se pudo leer el certificado {}: {e}", certificado.display()))?;
    if certs.is_empty() {
        return Err(format!("{} no tiene ningún certificado.", certificado.display()));
    }
    let llave = PrivateKeyDer::from_pem_file(llave).map_err(|e| format!("No se pudo leer la llave {}: {e}", llave.display()))?;
    // `ring` es lo que ya usa RAGIS para salir a la red; no trae cifrado poscuántico. Quien lo necesite, con un proxy delante
    #[allow(deprecated)]
    let cifrados = Arc::new(ring::default_provider());
    let mut c = ServerConfig::builder_with_provider(cifrados)
        .with_safe_default_protocol_versions()
        .and_then(|b| b.with_no_client_auth().with_single_cert(certs, llave))
        .map_err(|e| format!("El certificado y la llave no se pueden usar: {e}"))?;
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(c))
}

impl ConTls {
    pub fn nuevo(escucha: TcpListener, config: Arc<ServerConfig>) -> std::io::Result<ConTls> {
        let local = escucha.local_addr()?;
        let (envia, llegan) = mpsc::channel(64);
        // cada saludo va aparte y con límite de tiempo: quien no lo termina no detiene a los demás
        let (cifra, plazas) = (TlsAcceptor::from(config), Arc::new(Semaphore::new(256)));
        tokio::spawn(async move {
            loop {
                let Ok(plaza) = plazas.clone().acquire_owned().await else { return };
                // si quien escuchaba se fue, se suelta el puerto
                let llega = tokio::select! { _ = envia.closed() => return, r = escucha.accept() => r };
                let Ok((tcp, de)) = llega else {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                };
                let (cifra, envia) = (cifra.clone(), envia.clone());
                tokio::spawn(async move {
                    let _plaza = plaza;
                    if let Ok(Ok(t)) = tokio::time::timeout(Duration::from_secs(10), cifra.accept(tcp)).await {
                        let _ = envia.send((t, de)).await;
                    }
                });
            }
        });
        Ok(ConTls { llegan, local })
    }
}

impl Listener for ConTls {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.llegan.recv().await {
            Some(x) => x,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.local)
    }
}
