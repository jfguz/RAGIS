//! El freno a quien prueba contraseñas. Cuenta por correo y dirección, para que quien ataca desde su equipo no deje fuera
//! a la persona en el suyo; y por correo desde cualquier sitio, con un tope más alto, para quien ataca desde muchos.
use super::tls::ConTls;
use crate::auth::{BLOQUEO_SEG, MAX_FALLOS};
use crate::util::{ahora, Fallo, Res};
use axum::{extract::connect_info::Connected, http::{HeaderMap, StatusCode}, serve::IncomingStream};
use rusqlite::{params, Connection};
use std::net::{IpAddr, SocketAddr};
use tokio::net::TcpListener;

/// Desde cualquier sitio, estos fallos en una hora cierran ese correo hasta que pase la hora.
pub const TOPE: usize = 50;
const HORA: i64 = 3600;

/// Quién está al otro lado de la conexión, con y sin HTTPS propio.
#[derive(Clone, Copy, Debug)]
pub struct DeDonde(pub SocketAddr);

impl Connected<IncomingStream<'_, TcpListener>> for DeDonde {
    fn connect_info(x: IncomingStream<'_, TcpListener>) -> Self {
        DeDonde(*x.remote_addr())
    }
}

impl Connected<IncomingStream<'_, ConTls>> for DeDonde {
    fn connect_info(x: IncomingStream<'_, ConTls>) -> Self {
        DeDonde(*x.remote_addr())
    }
}

/// La dirección desde la que se entra. `X-Forwarded-For` lo escribe cualquiera: solo cuenta si la conexión viene del proxy
/// declarado en `servidor.json`, y de ella solo lo último, que es lo que añadió él.
pub fn direccion(de: Option<DeDonde>, h: &HeaderMap, proxy: &str) -> String {
    let Some(ip) = de.map(|d| d.0.ip().to_canonical()) else { return String::new() };
    let es_el_proxy = proxy.trim().parse::<IpAddr>().is_ok_and(|p| p.to_canonical() == ip || (p.is_loopback() && ip.is_loopback()));
    let dicha = || h.get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?.rsplit(',').next()?.trim().parse::<IpAddr>().ok();
    match es_el_proxy.then(dicha).flatten().map_or(ip, |x| x.to_canonical()) {
        IpAddr::V4(x) => x.to_string(),
        // una casa o un equipo tienen un tramo /64 entero: cambiar de dirección dentro de él no da más intentos
        IpAddr::V6(x) => { let s = x.segments(); format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3]) }
    }
}

/// Hasta cuándo no se puede probar con ese correo desde esa dirección; 0 si se puede.
fn hasta(con: &Connection, correo: &str, direccion: &str, ya: i64) -> rusqlite::Result<i64> {
    let v: Vec<(i64, bool)> = con.prepare("SELECT fecha, direccion=?2 FROM intentos WHERE correo=?1 ORDER BY fecha")?.query_map([correo, direccion], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let (mut seguidos, mut hasta) = (0, 0);
    for (fecha, _) in v.iter().filter(|x| x.1) {
        seguidos += 1;
        if seguidos == MAX_FALLOS {
            (seguidos, hasta) = (0, fecha + BLOQUEO_SEG);
        }
    }
    let hora: Vec<i64> = v.iter().map(|x| x.0).filter(|f| *f > ya - HORA).collect();
    if hora.len() >= TOPE {
        hasta = hasta.max(hora[hora.len() - TOPE] + HORA);
    }
    Ok(hasta)
}

/// Vale también para los correos que no existen: la respuesta no dice si hay alguien con ese correo.
pub fn frenado(con: &Connection, correo: &str, direccion: &str) -> Res<()> {
    let ya = ahora();
    limpiar(con)?;
    let falta = hasta(con, correo, direccion, ya)? - ya;
    if falta > 0 {
        let min = (falta as f64 / 60.0).ceil();
        return Err(Fallo(StatusCode::TOO_MANY_REQUESTS, format!("Demasiados intentos fallidos. Espera {min} min.")));
    }
    Ok(())
}

/// La dirección de alguien es un dato suyo: no se guarda más de lo que hace falta para contar.
pub fn limpiar(con: &Connection) -> rusqlite::Result<usize> {
    con.execute("DELETE FROM intentos WHERE fecha<?", [ahora() - 86_400])
}

pub fn fallo(con: &Connection, correo: &str, direccion: &str) -> Res<()> {
    con.execute("INSERT INTO intentos(correo, direccion, fecha) VALUES (?,?,?)", params![correo, direccion, ahora()])?;
    Ok(())
}

/// Entró bien: se olvidan sus fallos desde ahí. Los de otros sitios siguen contando.
pub fn acierto(con: &Connection, correo: &str, direccion: &str) -> Res<()> {
    con.execute("DELETE FROM intentos WHERE correo=? AND direccion=?", [correo, direccion])?;
    Ok(())
}

/// Con una invitación nueva se empieza de cero.
pub fn olvidar(con: &Connection, correo: &str) -> Res<()> {
    con.execute("DELETE FROM intentos WHERE correo=?", [correo])?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_donde_llega() {
        let d = |ip: &str| Some(DeDonde(SocketAddr::new(ip.parse().unwrap(), 4000)));
        let h = |v: &[&str]| { let mut h = HeaderMap::new(); v.iter().for_each(|x| { h.append("x-forwarded-for", x.parse().unwrap()); }); h };
        assert_eq!(direccion(None, &h(&["9.9.9.9"]), "127.0.0.1"), "");
        assert_eq!(direccion(d("192.168.1.7"), &h(&["9.9.9.9"]), ""), "192.168.1.7", "sin proxy declarado, la cabecera no cuenta");
        assert_eq!(direccion(d("192.168.1.7"), &h(&["9.9.9.9"]), "127.0.0.1"), "192.168.1.7", "ni si la conexión no viene de él");
        assert_eq!(direccion(d("::ffff:127.0.0.1"), &h(&["1.1.1.1, 9.9.9.9"]), "127.0.0.1"), "9.9.9.9", "lo último, que es lo que pone el proxy");
        assert_eq!(direccion(d("::1"), &h(&["1.1.1.1", "9.9.9.9"]), "127.0.0.1"), "9.9.9.9");
        assert_eq!(direccion(d("127.0.0.1"), &h(&["cualquier cosa"]), "127.0.0.1"), "127.0.0.1");
        assert_eq!(direccion(d("2001:db8:1:2:aaaa::1"), &h(&[]), ""), direccion(d("2001:db8:1:2:bbbb::9"), &h(&[]), ""));
        assert_ne!(direccion(d("2001:db8:1:2::1"), &h(&[]), ""), direccion(d("2001:db8:1:3::1"), &h(&[]), ""));
    }

    #[test]
    fn cinco_desde_un_sitio_y_cincuenta_desde_todos() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(super::super::ESQUEMA).unwrap();
        let pon = |dir: &str, fecha: i64| con.execute("INSERT INTO intentos VALUES ('v@x.org', ?, ?)", params![dir, fecha]).unwrap();
        let t = 1_000_000;
        (0..4).for_each(|i| { pon("a", t + i); });
        assert_eq!(hasta(&con, "v@x.org", "a", t + 9).unwrap(), 0);
        pon("a", t + 9);
        assert_eq!(hasta(&con, "v@x.org", "a", t + 9).unwrap(), t + 9 + BLOQUEO_SEG);
        assert_eq!(hasta(&con, "v@x.org", "b", t + 9).unwrap(), 0, "desde otro sitio se entra");
        assert_eq!(hasta(&con, "otra@x.org", "a", t + 9).unwrap(), 0);
        // pasado el bloqueo vuelve a haber cinco intentos
        let u = t + 9 + BLOQUEO_SEG;
        pon("a", u);
        assert!(hasta(&con, "v@x.org", "a", u).unwrap() <= u);
        // desde muchos sitios, cuatro cada uno: al llegar a 50 en una hora se cierra para todos hasta que pasa la hora del primero
        for i in 0..44 {
            pon(&format!("m{}", i / 4), u + i);
        }
        let ya = u + 44;
        assert_eq!(hasta(&con, "v@x.org", "b", ya).unwrap(), t + HORA);
        assert!(hasta(&con, "v@x.org", "b", t + HORA + 1).unwrap() <= t + HORA + 1);
    }
}
