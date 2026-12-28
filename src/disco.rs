//! Si el disco donde está una carpeta está cifrado. Importa cuando se guardan entrevistas o respuestas de participantes.
use std::path::Path;

/// El volumen donde está la carpeta, que puede no ser el del sistema. `None` si no se puede saber.
pub fn cifrado(carpeta: &Path) -> Option<bool> {
    let corre = |p: &str, a: &[&str]| std::process::Command::new(p).args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let carpeta = carpeta.canonicalize().ok()?;
    let carpeta = carpeta.to_str()?;
    if cfg!(target_os = "macos") {
        // la última columna de «df -P» es el punto de montaje, que puede llevar espacios
        let df = corre("/bin/df", &["-P", carpeta])?;
        let monte = df.lines().last()?.split_once("% ")?.1.trim().to_string();
        return volumen_cifrado(&corre("/usr/sbin/diskutil", &["info", &monte])?);
    }
    let origen = corre("findmnt", &["-no", "SOURCE", "--target", carpeta])?;
    // un subvolumen de btrfs sale como «/dev/mapper/x[/sub]»
    let origen = origen.trim().split('[').next()?.to_string();
    corre("lsblk", &["-sno", "TYPE", &origen]).map(|t| t.lines().any(|l| l.trim() == "crypt"))
}

fn volumen_cifrado(info: &str) -> Option<bool> {
    let dice = |campo: &str| info.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim() == campo).map(|(_, v)| v.trim().starts_with("Yes"));
    match (dice("FileVault"), dice("Encrypted")) {
        (None, None) => None,
        (a, b) => Some(a == Some(true) || b == Some(true)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_mira_el_volumen_y_no_el_sistema() {
        assert_eq!(volumen_cifrado("   Volume Name:  Data\n   FileVault:                 Yes\n"), Some(true));
        assert_eq!(volumen_cifrado("   Encrypted:                 No\n   FileVault:                 No\n"), Some(false));
        assert_eq!(volumen_cifrado("   Encrypted:                 Yes (Unlocked)\n"), Some(true));
        assert_eq!(volumen_cifrado("   File System Personality:   ExFAT\n"), None);
        assert_eq!(cifrado(Path::new("/no/existe")), None);
    }
}
