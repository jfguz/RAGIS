# RAGIS para un equipo

Un solo equipo hace de servidor y cada persona entra con su navegador y su cuenta. Cada investigación es un **proyecto** con su propia
carpeta y su propia base de datos: lo de uno no se ve desde otro. El modo personal no cambia: este servidor va aparte y no toca tu
biblioteca.

*In English: [TEAMS.md](TEAMS.md).*

## Ponerlo en marcha

1. **Instálalo.** `sh instalar.sh`, y elige *Servidor para un equipo*. Pregunta cómo se entra, quién administra y cuándo arranca, y al
   final enseña una dirección para que quien administra ponga su contraseña en el navegador. Está paso a paso en
   [INSTALAR.md](INSTALAR.md#un-servidor-para-un-equipo).
2. **Cómo se entra.** Desde el propio equipo, sin más. Para los demás hace falta HTTPS, porque sin cifrar las contraseñas viajarían a la
   vista; RAGIS se niega a escuchar fuera sin certificado. Hay dos formas:

   - **Con un proxy que ya tenga HTTPS** (Caddy, nginx, Tailscale Serve). Es lo más sencillo. El instalador deja un ejemplo para Caddy y
     otro para nginx, con tus datos, en la carpeta `servicio/`.
   - **Con el certificado de tu institución:** dos archivos PEM, el certificado y la llave.

3. **Da de alta a las personas** (Personas → Dar de alta) y mándales su dirección por un medio de confianza. Vale una vez y siete días.
   RAGIS no envía correos.
4. **Crea los proyectos** (Todos los proyectos → Proyecto nuevo) y di quién dirige cada uno. Esa persona añade a las demás.

Para empezar un proyecto con una biblioteca personal que ya existe, con el servidor parado:

```sh
bin/rust-ragis equipos traer /ruta/a/otro/ragis "Sentido de vida y jubilación" ana@universidad.edu
```

La copia lleva los documentos, sus archivos, las notas, las matrices y el índice. No lleva las claves ni las carpetas de la otra
instalación, y la original no se toca.

### Que arranque solo

El instalador lo deja con tu cuenta, al entrar en ella, o con el equipo. Para lo segundo escribe `servicio/con-sudo.sh`: léelo y ejecútalo
tú. En Linux crea una cuenta del sistema solo para RAGIS; en macOS usa la tuya, salvo que indiques otra. Quien pueda leer esa carpeta puede
leer todos los proyectos.

### Sin el instalador

Lo elegido está en `equipos/servidor.json`. Se cambia volviendo a ejecutar el instalador o, con el servidor parado, a mano:

```sh
bin/rust-ragis equipos activar ana@universidad.edu "Ana Pérez"      # la primera vez
bin/rust-ragis equipos configurar --nombre ragis.universidad.edu --proxy 127.0.0.1
bin/rust-ragis equipos configurar --ayuda                           # todo lo demás
bin/rust-ragis equipos servir
bin/rust-ragis equipos invitar ana@universidad.edu                  # otra dirección para la contraseña
```

`proxy` es la dirección IP del programa que va delante; sin ninguno, `no`. Sirve para saber desde dónde entra cada persona: si hay un proxy
y no lo dices, para RAGIS todas llegan desde la misma dirección. Se lee lo último de `X-Forwarded-For`, así que el proxy tiene que ponerla
él: Caddy y Tailscale Serve ya lo hacen; en nginx, `proxy_set_header X-Forwarded-For $remote_addr;`.

## Quién puede hacer qué

Todas las personas de un proyecto ven la biblioteca y lo que se ha hecho en él. Lo demás son nueve permisos. El papel solo pone los de
partida; después se cambian uno a uno en **Ajustes → Personas**.

| Permiso | Qué permite | Dirección | Codirección | Investigación | Asesoría | Revisión | Asistencia |
|---|---|:-:|:-:|:-:|:-:|:-:|:-:|
| Biblioteca | Añadir, corregir y quitar artículos, y buscar en bases científicas | ● | ● | ● | | | ● |
| Análisis de la literatura | Recortes, códigos, notas, matrices, escalas, metaanálisis y mapas | ● | ● | ● | ● | | |
| Revisión sistemática | Cribar, juzgar el riesgo de sesgo y resolver desacuerdos | ● | ● | ● | | ● | ● |
| Escritura | El plan, los borradores y las respuestas a revisores | ● | ● | ● | | | |
| Datos del estudio | Las tablas y las entrevistas de participantes | ● | ● | ● | | | |
| Modelos de IA | Preguntar a la biblioteca y pedir propuestas al modelo | ● | ● | ● | ● | | |
| Sacar archivos | Descargar informes, tablas, referencias y paquetes | ● | ● | ● | | | |
| Ajustes del proyecto | Modelo, claves, copias y archivo de auditoría | ● | ● | | | | |
| Personas | Añadir personas y cambiar sus permisos | ● | | | | | |

- Nadie da un permiso que no tiene, ni cambia los suyos.
- Quitar a alguien vale desde su siguiente petición. Lo que hizo se queda, con su nombre.
- **Las entrevistas y las tablas de participantes** no aparecen en ninguna pantalla, búsqueda ni respuesta para quien no tiene «Datos del
  estudio». Lo comprueba cada petición y, además, la propia base de datos. Los resúmenes o apartados que alguien escriba con ellas sí los ve todo el proyecto, igual que los análisis que se unan a
  «Mi investigación».
- **También piden «Datos del estudio»** descargar una copia de seguridad y leer lo que recibió la IA, porque ahí están las entrevistas.
- **Las tareas de otra persona** se ven sin su nombre ni su resultado si no tienes «Datos del estudio». Solo las para quien las empezó o
  quien lleva los ajustes del proyecto.
- **Al cribar entre dos personas, el servidor tapa lo que decidió la otra.** Más abajo está cómo.
- **Los correos y los permisos** de las demás personas solo los ve quien tiene «Personas». El resto ve nombres y papeles, y lo suyo.
- **No puede haber dos cuentas con el mismo nombre**, porque las decisiones y la auditoría lo llevan.
- **Administrar el servidor no da acceso a los proyectos.** Quien administra puede añadirse a uno, y queda anotado.

### Cribar a ciegas

En una revisión nueva, el cribado y el riesgo de sesgo van a ciegas. No depende de que nadie se ponga de acuerdo en no mirar:

- **Ves que un registro ya lo decidió otra persona, y quién, pero no qué decidió ni por qué.** Vale para todas las pantallas y descargas.
- **Lo ves cuando terminas lo tuyo:** todos los registros por título y resumen; después, todos los que pasan a texto completo; y en el
  riesgo de sesgo, estudio por estudio.
- **Desde entonces ya no cambias tu decisión a solas:** se acuerda en «Segunda persona», donde queda lo que dijo cada una.
- **Nadie decide por encima de otra persona.** Si dos deciden el mismo registro a la vez, la que llega después queda como segunda.
- **Mientras no terminas, los números del diagrama PRISMA son solo los tuyos.** Con los de todos se podría deducir cada decisión.
- **Si pasas los incluidos a la biblioteca y alguien sigue cribando, RAGIS te lo dice antes:** allí los ve todo el proyecto.
- **Quien tiene «Ajustes del proyecto» puede abrir las decisiones** desde el aviso o desde «Más». Queda anotado. También las puede leer en
  el archivo de auditoría y en las copias de seguridad: si va a cribar, mejor que no los abra antes de terminar.
- **Codificar una entrevista a ciegas** funciona igual: quien la codifica no ve los recortes, memos, ideas ni celdas de esa entrevista, ni los
  cambia, hasta comparar. Si lo deja a medias, ve lo de la otra persona y ya no puede volver a empezar.
  Mientras tanto no puede bajar copias de seguridad, el paquete reproducible ni el registro completo de la IA, porque lo llevan todo; no borra
  ni une códigos, y las variables sacadas de los códigos le salen vacías en Análisis. Lo que bajara antes de empezar no se puede retirar.

Las revisiones de una biblioteca que se trae con `equipos traer` empiezan con las decisiones abiertas y a nombre de quien la trae; se cierran
en «Más → Cribar a ciegas».

Lo que en el modo personal abre carpetas del equipo no existe aquí: importar una carpeta, leer tu Zotero, seguir un archivo mientras
escribes, escribir en Obsidian o instalar Python. Los archivos se suben desde el navegador.

## Cuando dos personas cambian lo mismo

Si otra persona cambió algo después de que tú lo abrieras, al guardar RAGIS te dice quién y hace cuánto, y no guarda nada hasta que elijas:
«Guardar lo mío» o «No guardar». Si no lo guardas, un texto largo se puede copiar del propio aviso. Dos celdas distintas de una matriz, o
las notas y las etiquetas de un artículo, no chocan.

- Lo que decide cada persona al cribar o al juzgar el riesgo de sesgo queda fuera: avisar diría que la otra ya decidió.
- Vale para lo que se corrige. Añadir, borrar o rellenar con el modelo no pregunta.
- Los cambios se recuerdan en memoria: al reiniciar el servidor se olvidan los de antes.
- No es escribir a la vez en el mismo texto, como en un documento en línea.

## Qué queda escrito

- **En cada proyecto**, el archivo de auditoría dice quién hizo cada cambio y cuándo.
- **En el servidor**, el registro dice quién entró, qué entradas se rechazaron (hasta 20 correos distintos por
  dirección cada diez minutos) y qué cambió en personas, papeles y proyectos. También
  cuándo alguien se llevó una copia de seguridad o el paquete reproducible.
- **«Intento sin permiso»** dice quién pidió algo que no le toca, y qué. La misma persona y la misma cosa, una vez cada diez minutos. No
  siempre es mala intención: basta con seguir un enlace a una pantalla que esa persona no puede abrir.

Cada anotación lleva la huella de la anterior, así que un cambio hecho a mano se nota. No impide que quien controla el equipo rehaga el
archivo entero: para eso, guarda de vez en cuando el sello fuera.

## Copias, contraseñas y comprobaciones

- Cada proyecto hace sus copias, como en el modo personal. La base de personas se copia una vez al día y se guardan las 14 últimas, en `equipos/respaldos/`.
  Todo está en `equipos/`: copia esa carpeta a otro disco cifrado.
- **Para volver a una copia de la base de personas**, para el servidor, aparta `equipos/equipos.sqlite` y, si están,
  `equipos.sqlite-wal` y `equipos.sqlite-shm`; copia la que elijas como `equipos/equipos.sqlite` y arranca. Los proyectos no cambian. Vuelven
  las personas, los permisos y las contraseñas de ese día: mira que nadie recupere un acceso que le habías quitado.
- **Mientras se recupera la copia de un proyecto, lo que guarde otra persona espera** unos segundos y queda en la base recuperada. Si algo
  largo se está guardando, RAGIS lo dice y no recupera nada hasta que acabe.
- **Cambiar la contraseña, restablecerla o dar de baja a alguien anula sus claves de la extensión del navegador** en todos los proyectos.
- Quien olvide su contraseña necesita otra invitación: **Personas → Restablecer contraseña**. Si es la única persona que administra,
  `rust-ragis equipos invitar <correo>` en el servidor.
- Cinco contraseñas equivocadas cierran ese correo diez minutos **desde esa dirección**: quien prueba desde su equipo no te deja fuera en el
  tuyo. Vale también para la contraseña actual al cambiarla. Con 50 fallos en una hora, desde donde sea, el correo se cierra para todos hasta que pase la hora; quien ya estaba dentro sigue, y
  otra invitación lo abre antes. Detrás de un proxy sin declarar, o en una red que sale por una sola dirección, todas las personas cuentan
  como la misma. La dirección de cada fallo se borra en uno o dos días, aunque la copia diaria de la base puede llevarla.
- La sesión se cierra tras 12 horas sin usarla y, en todo caso, a los 7 días.
- **Servidor** en el menú (o `rust-ragis equipos comprobar`) mira la conexión, el cifrado del disco donde está la carpeta, los permisos
  de los archivos y el registro.

## Qué no hace

- **No hay verificación en dos pasos ni entrada con la cuenta de la universidad.** Si tu comité las exige, ponlas en el proxy.
- Los archivos **no van cifrados por RAGIS**: cifra el disco (FileVault, LUKS). Quien administre el equipo puede leerlos.
- Hay **un modelo para todos**: las preguntas esperan su turno. Con un modelo local, varias personas preguntando a la vez lo notarán.
- Las pruebas de seguridad son del propio proyecto (`tests/equipos.rs`, `tests/convivencia.rs`). **No lo ha auditado nadie de fuera** y no
  sustituye la revisión de tu comité de ética ni de la unidad de protección de datos.
- **No busca programas maliciosos** en los archivos que se suben. Uno hecho para ocupar demasiado se rechaza.
