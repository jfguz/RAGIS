//! El certificado con el que el panel de Word habla por https con este equipo: solo vale para «localhost» y no puede firmar
//! otros. RAGIS lo crea; que el sistema se fíe de él lo decide la persona, con su mano: aquí no se instala nada.
use rcgen::{CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose};
use std::path::{Path, PathBuf};

/// macOS no admite uno de servidor que dure más de 825 días.
const DIAS: i64 = 800;

pub fn rutas(datos: &Path) -> (PathBuf, PathBuf) {
    let d = datos.join("word");
    (d.join("ragis-word.crt"), d.join("ragis-word.key"))
}

/// Lo crea si falta. Devuelve si es nuevo.
pub fn asegurar(datos: &Path) -> Result<bool, String> {
    let (cert, llave) = rutas(datos);
    if cert.exists() && llave.exists() && caduca(datos).is_some_and(|d| d > 0) {
        return Ok(false);
    }
    let mal = |e: rcgen::Error| format!("No se pudo crear el certificado: {e}");
    let (c, k) = crear().map_err(mal)?;
    let no = |e: std::io::Error| crate::util::al_escribir("el certificado", &e);
    std::fs::create_dir_all(datos.join("word")).map_err(no)?;
    crate::util::solo_dueno(&datos.join("word"), 0o700);
    // la llave, vacía y cerrada antes de escribir nada en ella
    std::fs::write(&llave, "").map_err(no)?;
    crate::util::solo_dueno(&llave, 0o600);
    std::fs::write(&llave, k).map_err(no)?;
    std::fs::write(&cert, c).map_err(no)?;
    Ok(true)
}

fn crear() -> Result<(String, String), rcgen::Error> {
    let mut p = CertificateParams::new(vec!["localhost".to_string()])?;
    p.distinguished_name.push(DnType::CommonName, "RAGIS en este equipo (panel de Word)");
    p.is_ca = IsCa::ExplicitNoCa;
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let (ahora, dia) = (std::time::SystemTime::now(), std::time::Duration::from_secs(86_400));
    (p.not_before, p.not_after) = ((ahora - dia).into(), (ahora + dia * DIAS as u32).into());
    let k = KeyPair::generate()?;
    Ok((p.self_signed(&k)?.pem(), k.serialize_pem()))
}

/// Días que le quedan, según cuándo se creó el archivo.
pub fn caduca(datos: &Path) -> Option<i64> {
    let hecho = rutas(datos).0.metadata().ok()?.modified().ok()?.elapsed().map_or(0, |d| d.as_secs() as i64 / 86_400);
    Some(DIAS - hecho)
}

/// Su huella SHA-256, como la enseñan los sistemas: para comprobar que es este el que se acepta.
pub fn huella(datos: &Path) -> Option<String> {
    use tokio_rustls::rustls::pki_types::{pem::PemObject, CertificateDer};
    let c = CertificateDer::from_pem_file(rutas(datos).0).ok()?;
    let h = crate::util::sha256(c.as_ref()).to_uppercase();
    Some(h.as_bytes().chunks(2).map(|x| String::from_utf8_lossy(x).into_owned()).collect::<Vec<_>>().join(":"))
}

pub fn borrar(datos: &Path) {
    let (cert, llave) = rutas(datos);
    let _ = std::fs::remove_file(cert);
    let _ = std::fs::remove_file(llave);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_crea_una_vez_y_sirve_para_tls() {
        let datos = std::env::temp_dir().join(format!("rr-cert-{}", crate::util::unico()));
        assert!(asegurar(&datos).unwrap() && !asegurar(&datos).unwrap());
        let (c, k) = rutas(&datos);
        crate::equipos::tls::configurar(&c, &k).unwrap();
        assert_eq!(huella(&datos).unwrap().len(), 95);
        assert!(caduca(&datos).unwrap() > 700);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&k).unwrap().permissions().mode() & 0o777, 0o600);
        }
        borrar(&datos);
        assert!(huella(&datos).is_none());
        let _ = std::fs::remove_dir_all(datos);
    }
}
