# Seguridad

## Cómo informar de una vulnerabilidad

No abras un *issue* público. Usa el aviso privado de GitHub («Security → Report a vulnerability») del repositorio, o escribe a info@jfguz.com.
Incluye la versión (`rust-ragis --version`), el sistema operativo, los pasos para reproducirlo y qué podría hacer alguien
con ello. Responderé en 7 días; si se confirma, publicaré la corrección y el aviso juntos.

## Qué protege RAGIS (y qué no)

RAGIS está pensado para **un solo usuario en su propio equipo**:

- Solo escucha en `127.0.0.1`, rechaza cualquier `Host` ajeno (contra *DNS rebinding*), exige la cabecera
  `X-RAGIS-Peticion` y un `Origin` propio en todo cambio, no contesta a lo que pide otra página web, y aplica una política de contenido estricta (sin scripts ni
  estilos en línea).
- La contraseña es opcional (Argon2id, sesión en cookie `HttpOnly; SameSite=Strict`, bloqueo de 5 intentos, que vale para
  todos, también para ti). **Sin contraseña, otra cuenta del mismo equipo puede abrir RAGIS** en `127.0.0.1`. Las claves de APIs externas viven solo en `datos/config.json` y nunca salen enteras por la API.
- Las descargas de PDF de acceso abierto no siguen redirecciones a direcciones privadas ni al propio equipo.
- Los archivos que abres (PDF, Word, HTML…) se tratan como datos: su contenido nunca se ejecuta ni se muestra como HTML activo.
  Cada PDF se lee en un proceso aparte, con tope de tiempo y de memoria; los demás formatos tienen tope de tamaño (20 MB de texto y 80 MB al
  descomprimir).
- **Un artículo puede llevar órdenes escritas para una IA.** RAGIS quita las más corrientes y avisa, pero no todas. Lee la cita antes de
  fiarte de una respuesta.

**No está pensado para exponerse a internet.** Para entrar desde otro equipo hacen falta tres cosas: un programa que lleve la conexión
hasta `127.0.0.1` con cifrado (Tailscale Serve, Caddy…), escribir el nombre con el que entras en Ajustes → Contraseña, y poner una
contraseña. No hay auditoría de seguridad externa.

El **modo de equipos** es aparte y se activa a propósito. Fuera del propio equipo solo escucha con HTTPS, cada persona entra con su cuenta y
cada proyecto comprueba sus permisos en cada petición:

- Cinco contraseñas equivocadas cierran un correo diez minutos desde esa dirección, y 50 en una hora, desde cualquiera. `X-Forwarded-For`
  solo se cree si viene del proxy declarado en `servidor.json`.
- Lo que alguien pide sin tener permiso queda en el registro del servidor, que va encadenado.
- Los correos y los permisos de un proyecto solo los ve quien lleva sus personas.

Qué hace y qué no: [docs/EQUIPOS.md](docs/EQUIPOS.md).

## Qué datos salen del equipo
Ver [docs/PRIVACIDAD.md](docs/PRIVACIDAD.md). El modo sin red (Ajustes) corta las bases científicas y
los modelos externos. **No corta lo que lee un asistente conectado por MCP:** para eso hay que desconectarlo.

## Versiones con soporte
Solo la última versión publicada.
