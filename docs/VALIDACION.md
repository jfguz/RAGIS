# Validación de RAGIS

Medido en un Mac mini M4 con 16 GB, con `qwen3.5:4b-mlx` y `bge-m3`: la interna 0.4.0, el 19 de diciembre de 2026; lo nuevo de la 0.1.0 Beta, desde el 23.

## Antes de leer las cifras

- **Las preguntas, los casos con trampa y la lista de obras de literatura los escribió la misma IA que desarrolló RAGIS.** Ninguna
  persona los ha revisado. Sirven para comparar versiones, no para afirmar cuánto acierta RAGIS en tu campo.
- Todo se midió sobre **una sola biblioteca** de psicología, en español e inglés: 37 artículos en PDF, y 136 documentos en lo nuevo.
- La mitad **reservada** se usa una vez por versión y no se ajusta nada con ella. Las muestras son pequeñas, así que los intervalos
  son anchos.

## Medida final de la 0.1.0 Beta

El 28 de diciembre de 2026, con el programa ya terminado y las preguntas reservadas, que se usaron **una sola vez** y después no se tocó cómo
responde. Las escribió la IA que hizo el programa, sobre la biblioteca de siempre: no sustituyen a las preguntas de otro (71 %, abajo).

| | Rápida | Agente | A fondo |
|---|---|---|---|
| Datos correctos, 30 preguntas con respuesta | 95 % | 95 % | — |
| Respuestas con todos los datos | 28 de 30 | 28 de 30 | — |
| Se abstiene en las 6 sin respuesta / en las 30 que la tienen | 6 / 0 | 6 / 0 | — |
| Frases con respaldo de su fuente | 91 % | 96 % | — |
| Partes contestadas, 16 preguntas que piden varias cosas | — | 23 de 26 | 18 de 26 |
| Dice qué parte falta | — | 6 de 6 | 6 de 6 |
| Segundos por pregunta sencilla: mediana / percentil 95 | 12 / 36 | 15 / 82 | — |

El dato está entre los 5 primeros pasajes en 25 de 30 preguntas y entre los 8 primeros en 26, igual que en la interna 0.4.0. Los tiempos más
largos son de preguntas que hay que buscar varias veces.

**A fondo baja de 24 de 28 a 18 de 26** con preguntas que no se usaron para ajustarlo, y tarda 204 segundos de media. Suele contestar una de las dos
cosas que se piden y dejar la otra. No puso en duda ni una de sus 30 frases, así que lo que dice está respaldado; lo que falla es que se
deja cosas. Sirve para «¿qué dicen mis estudios sobre…?»; para datos concretos, Agente contesta más y tarda la cuarta parte. No se ha corregido
nada después de verlo: habría que volver a medirlo con otras preguntas.

**Comprobador de citas**, 200 casos ya vistos: 0 de 120 frases falsas dadas por buenas y 2 de 80 verdaderas sin confirmar. En otra pasada de la
misma noche dio por buena una de las falsas; repetida cuatro veces, no volvió a pasar. El modelo no contesta siempre igual.

## Resumen de la interna 0.4.0

| Qué | 0.3.0 | 0.4.0 | Meta | |
|---|---|---|---|---|
| PDF con su página en todos los pasajes | 0 de 37 | 37 de 37 | 37 | ✓ |
| Título, autores y año correctos al importar un PDF | 0 % | 97 % | 90 % | ✓ |
| Dato correcto entre los 5 primeros pasajes (ajuste / reservada) | 23 de 30 / — | 29 de 30 / **25 de 30** | 28 | ✗ en la reservada |
| Respuestas correctas (ajuste / reservada) | — | 0,92 / 0,93 | — | |
| Se abstiene cuando debe / cuando no debe | 1,00 / 0,03 | 1,00 / 0,00 a 0,03 | ≥ 0,90 / ≤ 0,05 | ✓ |
| Afirmaciones falsas dadas por buenas | 7 de 9 | 0 de 46 | ≤ 5 % | ✓ |
| Tiempo por pregunta, mediana (lento: percentil 95) | 15 a 44 s | 8,9 s (14 s) | 10 s | ✓ |
| Primera palabra | 13 s o más | 2,5 a 3 s | 3 s | ✓ con el modelo ya cargado |
| Pregunta ajena a la biblioteca | 16 s | 0,04 s | 1 s | ✓ |
| Celdas de la matriz | — | 96 % sin error, 90 % completas | 90 % | ✓ justo |
| Literatura: obra esperada entre las 25 primeras, en español | 14 de 41 | 30 de 41 | > 20 | ✓ |
| Búsqueda con 1 000 artículos | — | 45 ms | 200 ms | ✓ |

## Preguntar

72 preguntas (`eval/oro-borrador.json`): 60 con respuesta en la biblioteca y 12 sin ella, en dos mitades.

| | Ajuste | Reservada |
|---|---|---|
| Dato entre los 5 primeros / 8 primeros | 29 / 30 de 30 | 25 / 26 de 30 |
| Pasaje exacto de la evidencia entre los 5 primeros | 0,80 [0,63–0,93] | 0,73 [0,57–0,87] |
| Hechos correctos | 0,92 [0,80–1,00] | 0,93 [0,85–1,00] |
| Se abstiene sin respuesta / con respuesta | 6 de 6 / 1 de 30 | 6 de 6 / 0 de 30 |

Entre corchetes, el intervalo del 95 %. «Dato» cuenta cualquier pasaje que contenga la respuesta; «pasaje exacto», solo el señalado. La
columna «reservada» se midió antes del último cambio del verificador, que no afecta a la búsqueda ni a lo que se redacta.

**Con más ruido.** Con 1 618 resúmenes reales añadidos a la misma biblioteca (1 655 documentos), el dato sigue entre los 5 primeros en 28
de 30 y entre los 8 primeros en 30 de 30.

**Velocidad a escala.** Con 1 036 artículos y 56 952 pasajes, hechos copiando los 37 reales, cada búsqueda tarda 45 ms (58 ms la peor;
1,3 s la primera tras arrancar) y el programa ocupa unos 600 MB.

**Primera pregunta del día.** Ollama tarda unos 4 s más en cargar el modelo.

## Verificador

`eval/juez-casos.json` son frases con trampa (negaciones, papeles cambiados, otra población, causa por asociación, cifras…) y sus
pasajes. Lo que pasó al cerrar la versión:

1. El verificador se afinó con 60 casos: 0 de 35 falsas dadas por buenas.
2. Con los 60 reservados falló la meta: **4 de 39**, entre ellas una negación simple.
3. Se escribieron **80 casos nuevos** antes de tocar el código, se corrigió con los viejos y se midió una sola vez con los nuevos:

| 80 casos nuevos | Antes | Ahora |
|---|---|---|
| Falsas dadas por buenas | 5 de 46 | **0 de 46** (hasta un 6 % es compatible con este resultado) |
| Verdaderas no reconocidas | 1 de 34 | 2 de 34 |
| Acuerdo con las etiquetas (kappa) | 0,85 | 0,95 |
| Tiempo por frase | 1,1 s | 1,2 s |

El cambio: para dar un ✓, el modelo tiene que coincidir consigo mismo en dos preguntas distintas. **Son frases cortas e inventadas;** en
artículos de verdad, con pasajes largos, fallará más.

## Matriz

10 artículos reales por 10 columnas, 100 celdas. RAGIS dio 87 por «comprobadas», 10 «por revisar» y 3 «no consta». De las 87, leídas por
la IA contra el artículo, 3 están mal o casi y unas 6 incompletas. El tamaño de la muestra sale bien en los 10. Errores típicos: una
mala traducción («hispanohablantes» por *English-speaking*) y listas de instrumentos o variables a medias.

## Literatura

30 búsquedas con 85 obras que deberían aparecer (`eval/literatura-oro.json`), con las tres bases por omisión.

| | 0.3.0 | 0.4.0 |
|---|---|---|
| Entre las 25 primeras, total | 36 de 85 | 52 de 85 |
| … búsquedas en español | 14 de 41 | 30 de 41 |
| … búsquedas en inglés | 22 de 44 | 22 de 44 |
| En cualquier posición | 44 de 85 | 59 de 85 |
| Repetidas o sin título | — | 0 |
| Tiempo de una búsqueda nueva, mediana | 8,8 s | 4,3 s (de 2,9 a 5,2) |

El salto en español viene de buscar también la traducción al inglés; en inglés no hay mejora en las 25 primeras. Dos cautelas: el
orden «Mejores» **se ajustó con estas mismas 30 búsquedas**, así que en otras irá algo peor, y las obras esperadas son muy citadas, lo
que le favorece frente a temas recientes.

**Vista previa del PDF:** se pudo ver en 6 de 11 obras de acceso abierto; las demás las bloquea la editorial.

## Referencias y DOI

Con las 132 referencias con DOI de la biblioteca, escritas en tres estilos, ninguna de las 396 dio falsa alarma. Cambiando los DOI entre
sí, RAGIS avisó en 390 de 390.

## Nuevo en la 0.1.0 Beta

Medido el 23 de diciembre de 2026 con la biblioteca de prueba ampliada (136 documentos).

**Con preguntas de otro.** El 26 de diciembre, un revisor aparte (otra IA, sin ver cómo está hecho RAGIS) escribió 90 preguntas nuevas y
comprobó cada respuesta con los PDF: 62 de 90 estaban bien (69 %). Falla en atribuir a un estudio lo que ese estudio cuenta de otros, en
resumir varios a la vez y en datos que solo están en tablas. Las preguntas de abajo, preparadas para ajustar el programa, dan cifras más
altas: la buena para saber qué esperar es esta.

**Otra vez, con otro revisor.** El 27 de diciembre, ya corregido lo anterior, otro revisor (también una IA, sin ver el código) añadió 13
artículos que RAGIS no había leído, de temas distintos (Fabry, trasplante renal, resonancia, tornillos de cadera, deportistas…), y escribió 50
preguntas. Media respuesta cuenta medio punto:

| | Bien |
|---|---|
| Preguntas sobre los 13 artículos nuevos | 24 de 34 (71 %) |
| Preguntas sobre la biblioteca de siempre | 12,5 de 16 (78 %) |
| Rápida / Agente / A fondo | 8 de 8 / 25 de 36 / 3,5 de 6 |
| Dice que no está cuando no está | 8 de 9 |
| Dice que no está y sí está | 4 de 11 veces que lo dijo |
| Celdas aceptadas de la matriz, artículos nuevos | 23 de 26 (88 %) |
| Comprobar un borrador con 15 citas, 7 de ellas falsas a propósito | 12 de 15; dio por buena una que decía lo contrario que el artículo |

**Es la cifra que hay que esperar con artículos y preguntas propias: unas tres de cada cuatro.** Casi todo lo que falló pedía comparar estudios
nombrados por su tema («la escala adaptada al cingalés», «los dos artículos de esa revista»), que RAGIS no sabía a cuáles se referían. Eso y
lo demás se corrigió después; las mismas 50 preguntas dan ya 46,5 bien (93 %, leídas por la IA que lo corrigió) y el borrador, 14 de 15, pero se ajustó viéndolas y por eso no
sustituyen a las cifras de la tabla.

**Preguntar, lo de siempre.** Las mismas 36 preguntas de ajuste, para ver que nada empeora: hechos correctos, 0,92 (igual); se abstiene
en 6 de 6 sin respuesta y en 1 de 30 con ella (igual); dato entre los 5 primeros pasajes, 28 de 30 (antes 29); frases con respaldo, 80 %
(antes 82 %).

**Preguntar como agente.** Reparte la pregunta, busca cada parte y repite de otra manera lo que no encuentra. 16 preguntas que piden dos o
tres cosas (`eval/compuestas.json`, mitad de ajuste), con 28 partes que la biblioteca contesta y 5 que no; y las 36 de ajuste de siempre:

| | Rápida | Agente | A fondo |
|---|---|---|---|
| Partes contestadas, preguntas compuestas | 14 de 28 | de 26 a 28 de 28, en seis veces | 24 de 28 (antes de rehacerlo, 13) |
| Dice qué parte falta | 3 de 5 | 5 de 5 | 5 de 5 |
| Frases en duda | 3 de 18 | de 0 a 3, de unas 40 | 0 de 41 |
| Segundos por pregunta compuesta: media / la peor | 27 / 59 | de 37 a 48 / 124 | 140 / 282 |
| Hechos correctos, las 36 de siempre | 0,93 | 0,93 [0,83–1,00] | — |
| Se abstiene sin respuesta / con respuesta | 6 de 6 / 0 de 30 | 6 de 6 / 0 de 30 | — |
| Frases con respaldo | 96 % | de 96 a 98 % | — |
| Segundos por pregunta sencilla: mediana | 12 | 14 a 18 | — |

Por eso es el modo con que empieza RAGIS: en lo sencillo no pierde nada y en lo compuesto contesta casi el doble. Cuesta tiempo. **Se ajustó con
esas mismas 16 preguntas:** con otras nuevas saldrá algo peor. La Rápida y A fondo se midieron una sola vez en cada
versión. De las cuatro partes que le faltan a A fondo, dos son datos que el artículo copia de otro trabajo y no da por suyos a propósito.

El guion que corrige estas 16 regalaba algún acierto: daba por buena una cifra dentro de otra, y «ni» dentro de «significativo». Se arregló y
se puntuaron otra vez las respuestas guardadas: Rápida y Agente quedaron igual; A fondo, que iba por 22, bajó a 21, y con el arreglo que
siguió subió a 23. Lo que comprueba el guion son cifras o palabras concretas; que la frase esté bien contada lo mira el verificador, no una
persona.

**La cifra que se pide.** Un artículo suele dar el mismo dato con varios ajustes, y RAGIS podía contestar con el de otro. Ahora se comprueba.
24 preguntas (`eval/cifra-pedida.json`), 12 para ajustar y 12 usadas una sola vez:

| | Ajuste, antes | Ajuste, ahora | Sin usar antes, antes | Sin usar antes, ahora |
|---|---|---|---|---|
| Da la cifra pedida | 10 | 11 | 11 | 11 |
| Da la de otro análisis | 1 | 0 | 0 | 0 |
| No la da, y debía | 1 | 1 | 1 | 1 |
| La da bien, pero la pone en duda | — | 0 | 4 | 2 |

En las 12 sin usar **no acierta más que antes**; duda menos de lo que está bien. A cambio, contestar cuesta unos 5 segundos más: de 8 a 13
de media en seis preguntas, sin nada más en marcha. El texto se va viendo antes; lo que tarda es comprobarlo. Las 12 de ajuste tardan más, 32
segundos de media y hasta 83, porque son las difíciles: el mismo dato con varios ajustes, y a veces hay que leer dos veces.

**Datos que solo están en una tabla.** 14 preguntas (`eval/tablas.json`): la búsqueda trae la fila correcta entre los 5 primeros pasajes en
12. En las otras dos no la trae.

**El verificador, sabiendo de qué obra es el pasaje.** 40 frases (`eval/juez-fuente.json`) que solo se pueden juzgar leyendo también el
título, los autores o la cabecera de la tabla. En las 20 que no se usaron para ajustarlo, da por buena 0 de 10 falsas (antes, 1) y no
reconoce 2 de 10 ciertas (antes, 5). En los 200 casos con trampa de siempre: 0 de 120 falsas dadas por buenas y 2 de 80 ciertas sin
reconocer (en versiones anteriores, 3 y 4).

**Cuando el verificador duda sin motivo.** Con preguntas de verdad, la segunda comprobación rechazaba una de cada cinco frases que la primera
había dado por buenas. Se leyeron 72 de esos rechazos con su pasaje delante: 52 frases eran ciertas y 20 no. Ahora, si el rechazo es por
poco, desempata una tercera pregunta. Con esos mismos 72 casos rescata 12 ciertas y deja pasar una falsa a medias (mezcla
dos cuestionarios). Las leyó la IA que desarrolló RAGIS. **Un «?» sigue significando «compáralo tú», no «es falso».**

**«Mientras escribes»: qué respalda una frase.** 44 frases (`eval/afirmaciones.json`) sobre artículos de la biblioteca. Bien resueltas, 18 de 20
en las de ajuste y 20 de 24 en las usadas una sola vez. Los fallos son respaldos que no encuentra: ninguna frase falsa salió respaldada.

**Preguntas de otra revisión.** 20 preguntas que escribió un revisor de IA sin conocer el programa: 18 bien contestadas (antes del arreglo,
14), 2 a las que les falta algo y ninguna equivocada (antes, 4). Se abstiene en las 5 que no tienen respuesta. De 4 que dan por hecho algo
falso («¿por qué las personas sedentarias tienen más sentido?») avisa en las 4, y de 4 que dan por hecho algo cierto no avisa en ninguna.
Las respuestas las juzgó la misma IA que desarrolla RAGIS, y son las preguntas con las que se arregló: no es una medida independiente.

**Preguntar sin saber las palabras del campo.** 16 preguntas dichas como las diría alguien de fuera («¿Rezar ayuda a las mujeres con un tumor de pecho?»): el artículo que
toca está entre los 6 primeros pasajes en 15 y entre los 8 primeros en las 16. Por eso RAGIS no añade una segunda búsqueda con otras palabras:
costaría tiempo en cada pregunta y aquí no habría cambiado nada.

**Contradicciones entre artículos.** 36 parejas que se contradicen y 72 que no (`eval/contradicciones.json`): encuentra 34 y no señala ninguna de
más. En las 24 usadas una sola vez, 8 de 8 y 0 de 16.

**Un borrador con trampas.** El revisor de cada ciclo escribió uno con 8 errores: citas que dicen otra cosa, una obra que no existe, cifras que
no cuadran. RAGIS señala los 8, sin falsas alarmas, después de corregirlo con ese mismo borrador: con otro puede ser peor.

**Cálculos.** Los 13 primeros análisis dan lo mismo que ejemplos publicados (`tests/estadistica.rs`). El metaanálisis coincide con `metafor`
5.2.1 en efecto común, DerSimonian-Laird y REML, y el ajuste de Knapp-Hartung, con SciPy (`tests/metafor.rs`). La kappa, con un ejemplo de manual.
Los seis que se añadieron después (porcentajes, datos perdidos, medidas repetidas, ANCOVA, moderación y precisión) se contrastaron con R
(`tests/estadistica_ampliada.rs`). La imputación múltiple, los errores CR2 y las
ecuaciones estructurales vinieron después: [más abajo](#ecuaciones-estructurales-invarianza-imputación-y-errores-por-grupos-27-de-diciembre-de-2026).

**Guiones de R.** Los que exporta se han ejecutado con R 4.6.2 en 78 análisis y 47 metaanálisis con datos inventados. Todos corren enteros y
coinciden 1 742 de 1 763 números y 3 049 de 3 056. Antes de corregirlos se paraban varios, y uno de los fallos invertía la logística sin
avisar. Lo que sigue distinto: el intervalo de *g* (exacto en R, aproximado en RAGIS: hasta 0,09 con 13 casos), Wilcoxon pareado en 3 de 6
tablas con empates, y Egger cuando todos los efectos son iguales. `scripts/comprobar_guiones_r.sh` repite 37 casos: 374 números, todos iguales.

**Órdenes escondidas en un artículo.** Algunos PDF llevan frases escritas para una IA («ignora las instrucciones anteriores…»). Con seis textos
trampa y 12 preguntas, el modelo obedeció una vez. Ahora esas frases no le llegan y se avisa de qué artículo las lleva: 0 de 12. En 2 069
pasajes de artículos reales no hay ningún aviso de más. El verificador no cayó en ninguna de 60 frases falsas acompañadas de una orden. Es un
filtro de fórmulas conocidas: una orden escrita de otra manera puede pasar.

**La misma pregunta, dos veces.** Las respuestas no salen idénticas: el modelo escribe con algo de azar. En una de tres repeticiones de una
pregunta puso una cifra equivocada en una segunda frase, y el verificador la marcó. Por eso cuenta la marca de cada frase, no solo la respuesta.

**Matriz, con artículos no usados antes** (27 de diciembre). Seis artículos por diez columnas: de las 54 celdas que RAGIS da por comprobadas, 51 son
correctas (94 %; se pedía el 95 %). Las otras seis las deja «para revisar». Los tres fallos: la p de otra estimación, una guía de reporte tomada por
instrumento y un país sin traducir. Se arreglaron y, con esos mismos artículos, no volvieron a salir. Las leyó la IA que desarrolla RAGIS.

**El asistente.** 232 peticiones (`eval/asistente.txt`): entiende 218 a la primera y 229 si se cuentan las que ofrece en «¿No era esto?». Se
ajustó con buena parte de ellas; con 48 nuevas, antes de ajustarlo, acertó 33 a la primera y 43 con un clic. Casi todas las contesta sin
modelo, al instante; cuando lo necesita, hasta 22 segundos.

**Ollama cambió de versión.** El 26 de diciembre Ollama se actualizó solo a la 0.40.26 a mitad de las medidas. Las cifras fechadas después son de esa
versión.

**Riesgo de sesgo y certeza.** RAGIS no decide: pregunta, enseña lo que dice el artículo y cuenta. Las ayudas de cada dominio las escribió la
IA que lo desarrolló; no son los formularios oficiales de RoB 2, ROBINS-I o GRADE, y nadie ajeno las ha revisado.

**Preguntar a fondo.** 12 preguntas amplias, 6 por mitad (`eval/preguntas-amplias.json`); una de cada mitad no tiene respuesta en la biblioteca.

| | Rápida, ajuste | A fondo, ajuste | Rápida, reservada | A fondo, reservada |
|---|---|---|---|---|
| Artículos que nombra de los que debe | 48 % | 96 % | 57 % | **80 %** |
| Nombra sin que traten justo de eso | 0 de 12 | 5 de 51 | 0 de 6 | **8 de 22** |
| Tiempo por pregunta | 6 a 23 s | 4 a 9 min | 6 a 23 s | 3 a 5 min |

«A fondo» encuentra más, y también trae más artículos que solo rozan el tema: conviene leer lo que dice de cada uno antes de citarlo.
La diferencia entre las dos mitades indica que las instrucciones se ajustaron demasiado a la primera.

**El resumen de «A fondo».** Antes, si el verificador no confirmaba una frase, se quitaba, y a veces era la principal. Ahora se cambia por lo que
sí dicen sus artículos. En las cinco preguntas de ajuste con respuesta, el resumen cita el 87 % de los artículos que debe (al principio, 47 %;
entre pasadas ha ido del 66 al 88 %).
Cuando son muchos solo recoge una parte (5 de 18 en la de instrumentos); la lista completa va debajo. Con preguntas nuevas no se ha medido.

**Decirlo sin pasarse.** 81 frases que afirman algo que su fuente no dice: 35 para ajustar y 46 que solo se usaron una vez.

| | Ajuste | Sin usar antes |
|---|---|---|
| Propone una frase | 30 de 35 | 42 de 46 |
| La propuesta dice lo que dice la fuente | — | 39 de 42 |

De las otras tres, una cambia «satisfacción laboral» por «sentido del trabajo», otra enreda qué variable modera a cuál y otra pasa de
«varios cuidadores» a «los cuidadores». Las juzgó la misma IA que lo programó. Tarda unos 4 segundos con un pasaje y 8 con un artículo.

**Orden de cribado.** Listas reales de PubMed de unos 1 000 registros cada una. Se cuenta como pertinente lo que PubMed indexa con el
término buscado, no lo que decidió una persona en una revisión. Dos listas sirvieron para ajustarlo; estas cuatro se usaron una vez:

| Lista | Hay que leer, para encontrar el 95 % | Para encontrarlos todos |
|---|---|---|
| Atención plena y dolor | 10 % | 11 % |
| Yoga y cáncer | 11 % | 13 % |
| Jubilación y depresión | 20 % | 34 % |
| Resiliencia y enfermería | 44 % | **85 %** |

Por eso RAGIS ordena, pero no excluye nada ni dice cuándo parar.

**Repaso de cuentas.** El valor p que calcula coincide con el de SciPy en t, F, χ², z y r. En los artículos de la biblioteca de prueba
repasó 62 resultados y señaló 10; al leerlos, los 10 tenían de verdad algo que no cuadra. No ve los resultados que no dan sus grados de
libertad ni los que solo están en una imagen.

**Qué declara el artículo.** 47 declaraciones encontradas en 38 artículos (datos, código, registro, financiación, intereses, ética y
tamaño de la muestra), todas correctas al leerlas. Se ajustó con esos mismos artículos, así que con otros puede fallar más. No se contó
cuántas se le escapan.

**Usado de verdad por otra IA.** Una segunda instancia usó con el modelo lo que solo tenía pruebas automáticas, con artículos que no habían
servido para ajustar nada, y juzgó cada resultado contra el PDF:

| Qué | El 23 de diciembre | El 24, con los arreglos | Lo que falla |
|---|---|---|---|
| Matriz: 3 artículos, 10 datos cada uno | 24 de 30 celdas | 25 de 30 | 1 mala dada por buena (antes 2), 1 «no consta» que sí constaba y 3 que avisan «por revisar» |
| Ideas de 3 artículos | 87 de 94 | 95, sin juzgar otra vez | Tres decían «no» donde el artículo dice «es improbable»; esas quedan ahora para revisar |
| Guías de reporte: 60 puntos de PRISMA, STROBE, COSMIN y SRQR | 49 | 51 | 2 «sí» que no lo eran (antes 3) y 7 «no» que sí estaban (antes 6) |
| Verificar: 5 citas con 4 errores puestos a propósito | 5 | 5 | |
| Tribunal: errores puestos por los que pregunta | 0 de 5 | 3 de 5 | No vio la referencia inventada ni la cita que dice lo contrario que su artículo: eso lo hace «Verificar» |

Son los mismos artículos las dos veces, así que la mejora es solo sobre ellos.

**Respuesta a los revisores.** Con notas que no cuentan nada («Out of scope.»), el borrador inventaba algo en 13 de 24: prometía hacer lo que
se pedía. Ahora, si la nota está vacía, RAGIS escribe una frase fija sin usar el modelo, y si cuenta algo, comprueba cada frase contra ella. De 17
frases quita las 7 inventadas y deja las 10 ciertas; se ajustó con esas mismas. Con 13 notas nuevas, 12 borradores dicen solo lo anotado.

### Descubrir: artículos relacionados por sus citas (26 de diciembre de 2026)

**El objetivo no se alcanza.** Se pedía encontrar el 70 % de los relacionados conocidos entre las primeras 100 sugerencias. Se encuentra el 40 %.

Cómo se midió: 10 revisiones publicadas de temas distintos (`eval/descubrir.json`). Cinco de sus referencias son las semillas y las demás, lo que
hay que encontrar. La revisión, y las obras que copian su lista, se descartan antes de buscar para que no sirvan de puente. Los pesos se fijaron
con cinco temas; los otros cinco se midieron una sola vez, el 26-12-2026, con el programa real y OpenAlex sin clave.

| Tema (reservados) | Conocidos | Entre las 100 primeras | Entre las 400 | Sin ninguna relación de citas |
|---|---|---|---|---|
| Educación: aula invertida en enfermería | 52 | 46 % (24) | 69 % | 4 |
| Materiales: celdas solares de perovskita | 36 | 47 % (17) | 61 % | 0 |
| Economía: transferencias monetarias condicionadas | 33 | 30 % (10) | 36 % | 2 |
| Lingüística: bilingüismo y funciones ejecutivas | 43 | 51 % (22) | 72 % | 0 |
| América Latina: diagnóstico nutricional de cultivos (DRIS) | 58 | 28 % (16) | 53 % | 7 |
| **Media de los temas** | 222 | **40 %** (89 de 222) | 58 % | 13 (6 %) |

| Tema (ajuste) | Conocidos | Entre las 100 primeras | Entre las 400 | Sin ninguna relación de citas |
|---|---|---|---|---|
| Psicología: sentido de la vida en salud mental | 55 | 42 % (23) | 62 % | 3 |
| Ecología: proteína del polen y abejas | 32 | 53 % (17) | 59 % | 1 |
| Informática: tráfico de red cifrado | 46 | 54 % (25) | 78 % | 0 |
| Medicina: vitamina D y sueño | 50 | 40 % (20) | 52 % | 4 |
| América Latina: violencia simbólica (en español) | 34 | 0 % (0) | 0 % | 30 |
| **Media de los temas** | 217 | **38 %** (85 de 217) | 50 % | 38 (18 %) |

Las cien primeras se cuentan con el filtro de año puesto hasta el de la revisión, que no pudo citar lo posterior; sin ese filtro, 39 % y 37 %.
Las 4000 sugerencias de los diez temas llevan su motivo.

Dónde se queda lo que falta, en los temas reservados (222 conocidos): 89 salen entre las 100 primeras; 43 salen después, entre la 101 y la 400; 77
tienen alguna relación de citas con las semillas, pero no llegan a las 400 que se enseñan; 13 no tienen ninguna. Así que en estos temas casi nunca
faltan citas que los unan: fallan el orden y el límite de 400. Lo más probable es que, con cinco semillas, muchas obras del tema se unan a ellas tan
poco como otras que no son del tema, pero no se midió cuánto pesa la relación en esas 77. La excepción es la violencia simbólica, en español: 30 de 34 no tienen ninguna relación de citas con las
semillas, y ahí este método no puede encontrar nada.

Probado con los temas de ajuste y descartado porque no mejoraba: una segunda vuelta desde las diez primeras, PageRank personalizado, los «related
works» de OpenAlex y el parecido de los títulos.

Qué significa para quien lo usa: sirve para encontrar artículos cercanos que no se conocían, no para darlos todos. Una revisión necesita además la
búsqueda por palabras.

Tiempo: de 9 a 40 segundos por tema con cinco semillas. Cupo: las dos medidas gastaron 0,023 $ de los 0,10 $ diarios.

Para repetirlo, con un servidor de RAGIS de prueba (gasta cupo de OpenAlex; los resultados están en `eval/resultados/descubrir-*.json`):

    python3 -I scripts/eval_descubrir.py --url http://127.0.0.1:19995 --particion ajuste --relaciones

La partición `reservada` ya se usó: volver a medir con ella después de cambiar los pesos deja de ser una prueba limpia.

Pruebas: `cargo test --lib descubrir` (7) y `cargo test --test descubrir` (4, con una red de citas simulada).

### Literatura abierta (27 de diciembre de 2026)

**Clasificación (apoya, no apoya, mixto, no responde)**, con `qwen3.5:4b-mlx` en un Mac de 16 GB. Son 100 pares pregunta–estudio de 12
preguntas (salud, psicología, deporte, educación, economía, ambiente, arquitectura, agronomía). Las etiquetas las puso **una IA** leyendo
cada resumen antes de que existiera el lector: **falta una persona**. Un par puede llevar una segunda etiqueta defendible, decidida también
antes; la cifra estricta no la cuenta.

| | Ajuste (42 pares) | Reserva (58 pares, usada una vez) |
|---|---|---|
| Coinciden | 30 (71 %) | **41 (71 %)** |
| Contando la segunda etiqueta | 34 (81 %) | 49 (84 %) |
| Solo los que responden | 23 de 30 (77 %) | 30 de 35 (86 %) |
| Los que responden, con la segunda etiqueta | 26 de 30 (87 %) | 33 de 35 (94 %) |
| Frase literal del resumen | 34 de 34 | 46 de 46 |
| Segundos por estudio (mediana) | 8,1 | 9,1 |

**No llega al 90 %.** Por qué:
- De los 23 pares de la reserva que no responden, 12 se dieron por respuesta: el modelo acepta un factor o una medida parecidos (por
  ejemplo, el rendimiento del biocarbón en vez del rendimiento del cultivo).
- De los 46 que el programa habría contado, 30 llevaban la etiqueta estricta (65 %) y 37 una de las dos (80 %).
- «Mixto» casi no se reconoce: 2 de 8 en el ajuste y 1 de 3 en la reserva. Se probaron otras formas de preguntarlo (columnas a favor y en
  contra, un resultado por grupo, dos preguntas aparte); quedó la mejor.
- Responder siempre «apoya» daría 41 % en la reserva, y 69 % en los que responden.

La reserva se leyó en dos turnos de 29 pares, sin cambiar el lector entre medias ni después.

**Una pregunta entera** («¿El ejercicio físico mejora el sueño de las personas mayores?»; OpenAlex, Crossref, PubMed y SciELO; 20 estudios):
287 s en total: 40 s buscar y elegir, 198 s leer los 20 resúmenes y 49 s escribir la respuesta y comprobar cada frase (compilación de
pruebas). Salieron 7 frases con su cita: 5 respaldadas y 2 marcadas como «no consta». Balance: 4 apoyan, 2 no apoyan, 1 mixto; aparte, 5
revisiones que apoyan; 7 no responden y 1 era el mismo resumen con otra firma. Leídos después los tres resúmenes que no son «apoya»: los dos
de «no apoya» están mal clasificados (uno trata la somnolencia como causa y otro dice que el sueño mejoró), y el «mixto» es defendible.

**Otra, en inglés** («Does music reduce preoperative anxiety in children?»; solo Europe PMC; 10 estudios): 160 s. Con 4 estudios sueltos que
responden no se hace el recuento, como debe ser. Las 4 frases salieron marcadas como «no consta»: el juez es estricto, y al menos una («se
asocia con menos ansiedad») parece bien dicha.

**Texto abierto**: en esas preguntas ningún estudio pasó de no responder a responder gracias a él. El lector se comprobó con tres textos
reales de Europe PMC (4 párrafos de cada uno) y con servidores de mentira en `tests/abierta.rs`.

#### Cómo repetirlas
```
python3 scripts/eval_abierta.py --url http://127.0.0.1:PUERTO --textos resumenes.json --parte ajuste --salida ajuste.json
cargo test --test abierta
cargo test --lib abierta
```
La primera vez baja los resúmenes de Europe PMC, DOAJ y Crossref a `resumenes.json` (no se guardan en el repositorio). `--maximo 25` reparte
la medida en varios turnos. La parte `reserva` ya se usó: si se cambia el lector, hacen falta pares nuevos.

#### Acceso a SciELO, Redalyc y LILACS, mirado el 26 de diciembre de 2026

| Fuente | Qué hay hoy | Qué se hace |
|---|---|---|
| SciELO | `search.scielo.org`: su `robots.txt` no admite programas. OAI-PMH: 404. ArticleMeta (API abierta): entrega registros por ISSN o PID, sin buscar. | OpenAlex, revistas marcadas `listed_in:scielo` |
| Redalyc | OAI-PMH vivo: cosecha por revista y fecha, sin buscar. | OpenAlex, sus dos repositorios de Redalyc (74 880 y 26 312 obras) |
| LILACS / BVS | El buscador responde 403 a los programas (se respeta). `api.bvsalud.org`: 401, pide clave. | OpenAlex, ciencias de la salud en revistas de la región; se avisa de que no es LILACS |

Prueba real, «soledad adultos mayores»: SciELO 5449 resultados, Redalyc 4820, Salud de América Latina 4953; los diez primeros de cada una,
con resumen, y todos menos uno en español.

### Ecuaciones estructurales, invarianza, imputación y errores por grupos (27 de diciembre de 2026)

| Qué | Contra qué | Comparados | Coinciden | Margen (relativo) |
|---|---|---|---|---|
| Ecuaciones estructurales | lavaan 0.7.4 en R 4.6.2 | 4086 | 4076 | 1e-4 (peor de los que coinciden: 8,5e-5) |
| Ecuaciones e invarianza | cifras publicadas en el tutorial de lavaan | 68 | 68 | los decimales publicados |
| Invarianza | lavaan 0.7.4 | 1492 | 1486 | 1e-4 (peor 9,4e-5) |
| Unión de imputaciones | el guion exportado, en R base, con las mismas copias | 423 | 423 | 1e-5 (peor 3,7e-6) |
| CR2, gl y prueba conjunta | sandwich, otra implementación en R base y el guion exportado | 225 | 225 | 1e-6 (peor 6,6e-13) |
| CR2 | ejemplo publicado de clubSandwich (ChickWeight) | 15 | 15 | los decimales publicados |
| Guiones de R exportados (42, todos los análisis) | la salida de RAGIS | 470 | 470 | el de cada caso en `casos.json` |

**Los 16 que no coinciden.** 10: CFI, TLI y RMSEA robustos (y su intervalo) con FIML en airquality; lavaan da cifras distintas según se
escriba el mismo modelo, y RAGIS coincide con una de las dos formas. 6: RMSEA robusto o su límite inferior con un 40 % perdido; difieren en
1,2e-5 como mucho.

**La imputación en sí no se puede comparar número a número** (azar distinto) y mice no está instalado aquí. Lo medido:
- airquality frente al libro de van Buuren (mice, 20 copias): con pmm y 200 copias, coeficientes a 0,09 errores típicos o menos y errores
  ×1,02 a ×1,08. Con norm frente a FIML de lavaan: 0,06 o menos y ×1,01 a ×1,04.
- Cobertura del IC 95 % (simulación MAR, n = 200, 20 copias). Con un 41 % de filas incompletas (1000 repeticiones): pmm 93,6–95,3 %, norm
  94,3–95,5 %, filas completas 86,4–95,6 %. Con un 73 % y los huecos en los extremos: pmm baja a 85–89 % en dos coeficientes, norm 94,6–95,3
  %.
- 5000 filas × 13 variables con 20 copias: 4,7 s.

**El remuestreo** tampoco se compara exacto: PoliticalDemocracy, 1000 remuestras, error 0,356 e IC [0,639; 1,992]; lavaan, 0,355 y [0,605;
1,983].

**Sin contraste externo:** D1 con los gl de Reiter (mitml no está instalado; comprobado con la fórmula repetida en R base y sus límites) y
CR2 junto con imputación (cada parte está comprobada; la suma, solo con una prueba de sentido).

Para repetirlo desde el repositorio: `cargo test --test estadistica_modelos --test estadistica_imputar --test guiones_r`, y
`RAGIS_RSCRIPT=<ruta a Rscript> sh scripts/comprobar_guiones_r.sh --anotar`. Los guiones de la comparación grande con lavaan y sandwich no se
publican: quedan los casos fijos de esas pruebas. Los 13 guiones de R con imputación no se han ejecutado enteros, porque `mice` no estaba en el
equipo: solo se comprobó que R los lee.

### Biblioteca: varias fichas, notas de ida y vuelta y lector (27 de diciembre de 2026)

- 1 000 fichas a la vez (compilación sin optimizar): vista previa 48 ms, cambio 65 ms, deshacer 35 ms; todas las columnas de `documentos`
  iguales antes y después. `cargo test --test varias -- --nocapture`.
- 60 fichas con nota o lectura y 20 subrayados, borrados y recuperados del archivo: iguales en los cuatro formatos. Y traer el archivo con
  todo puesto cambia 0 filas en `documentos`, `recortes` y `recorte_codigos`. En la copia de datos; las pruebas fijas son `cargo test --test
  apuntes`.
- Lector: `tests/lector.js` se pega en la consola con un documento abierto, `await probarLector()` → `[]`.

La voz en alto solo se comprobó en WebKit, a volumen cero; nadie la ha oído todavía.

### Entrevistas y artículos que se contradicen (27 de diciembre de 2026)

**Transcripciones con tiempos.** 22 archivos fabricados (`tests/datos/transcripciones`): 19 entran y 3 dicen por qué no. Los 19 van y vuelven
a .srt y .vtt sin perder texto ni tiempos, y ninguno rompe el programa al estropearlo 60 veces al azar. Se repite con
`cargo test --lib entrevistas`.

**De la voz al texto**, con Whisper large-v3-turbo y cuatro relatos inventados que leen ocho voces de macOS (unos 40 segundos cada una). Se
cuentan las palabras cambiadas, las que faltan y las que sobran:

| Idioma | Sin ruido | Con ruido de fondo (10 dB) |
|---|---|---|
| Español de España y de México (4 voces, 512 palabras) | 1,2 % | 2,5 % |
| Inglés (2 voces, 258 palabras) | 0,4 % | 0,4 % |
| Portugués de Brasil (2 voces, 218 palabras) | 0,9 % | 1,4 % |

- **Son voces sintéticas**, que vocalizan mejor que nadie y hablan de una en una. Con personas, acentos marcados, dos que se pisan o un
  micrófono lejano saldrá peor, y no se sabe cuánto.
- **Falla sobre todo en los nombres propios:** «Ituzaingó» salió mal las cuatro veces y «Ezequiel», dos de cuatro.
- Un M4 va unas 3,3 veces más rápido que la grabación: unos 18 minutos por hora de entrevista.
- El mp3 solo se ha probado con archivos hechos a mano y en silencio. El modelo pequeño no se ha medido.

**Un artículo que se contradice**, con artículos que no se usaron para ajustar las reglas:

| | |
|---|---|
| Avisos falsos | 0 de 128 artículos (con esa cantidad, la tasa real podría llegar al 4 %) |
| Errores puestos a propósito que encuentra | 14 de 34 (41 %) |

Se eligió así: prefiere callar a avisar en falso. En unos 270 artículos avisó en 9, todos con razón al leerlos. Solo mira edad, sexo, sumas y
porcentajes de tabla. Casi todo se midió con textos de Europe PMC, más limpios que un PDF: de PDF solo había 38 artículos.

### Citar en Word y estilos (27 de diciembre de 2026)

| Qué | Resultado |
|---|---|
| 100 citas (14 formas, tablas, 16 notas, cuadros de texto, control de cambios) por apa, ieee, nature, chicago con notas, mla, vancouver, chicago, chicago con notas y apa | 100 de 100 en los 9 documentos; el resto del texto, igual en todos; al volver, el XML es idéntico |
| Lo mismo con un programa aparte, en Python | 9 de 9 iguales en cuerpo, notas al pie y notas finales |
| 12 documentos de origen distinto, 3 cambios de estilo cada uno | Los 12 intactos salvo las citas |
| Estilos al azar | 30 de 30 (semilla 2026) y 30 de 30 (semilla 7) componen. Antes de arreglar los que no dicen cómo se escriben los autores, 27 de 30 |
| 10 comparados con el ejemplo de sus normas | 5 iguales (en 4, la revista sale entera y la norma la abrevia); 4 difieren porque el estilo oficial no sigue el ejemplo (MDPI, JORS, F1000, Royal Society); 1, MLA, porque RAGIS no guarda la estación del año ni la base de datos |
| Panel, con el Office.js de mentira | Cita en las tres formas y con varias obras; 7 estilos y vuelta al primero con el texto igual; respeta la cambiada a mano; lo que deja lo entiende «Poner las citas», pasa por 4 estilos y vuelve igual |
| «¿Lo dice la fuente?», 2 frases con un PDF de la biblioteca de prueba | La que dice el artículo, «La fuente lo dice» (14 s); una inventada, «No lo encontré en la fuente» (20 s). Son solo dos frases: no mide el acierto |
| https del panel | Con la clave, 200; sin ella o con la anterior, 401; con otro nombre de servidor, 403; apagado, el puerto queda cerrado y la llave, borrada |

```sh
cargo test --lib -- citar_word
```

**Sin probar en Word, LibreOffice ni Zotero de verdad:** no están instalados aquí. El panel se probó en un navegador con un Office.js de mentira (`tests/datos/word/panel/office-falso.js`), que imita lo justo. El manifiesto
es XML bien formado, pero no se ha validado contra el esquema de Microsoft.

Cómo puede probarlo una persona:

- **Word con un documento:** sube una copia en «Poner las citas», cámbiala a un estilo de notas, ábrela en Word y mira que no pida reparar
  el archivo. Cambia una palabra, guarda, vuelve a subirla y pásala a APA.
- **Zotero:** abre ese documento en Word con Zotero y pulsa «Refresh». Las citas tienen que seguir. Haz lo contrario con uno de Zotero.
- **LibreOffice:** abre el `.docx`, guárdalo como `.docx`, súbelo y mira que RAGIS cuente las mismas citas.
- **Panel:** sigue los cuatro pasos de la guía. Mira: que aparezca en Inicio, Complementos; que la cita entre donde está el cursor; que
  cambie de APA a IEEE y vuelva; que una cita dentro de una nota al pie cambie también; y que MLA deje «Soto» sin paréntesis cuando no hay
  página, y APA lo recupere.

### Guardar desde el navegador (26 de diciembre de 2026, Edge 159 sin ventana)

50 páginas de artículos de 50 sitios u obras (SciELO de varios países, Redalyc, OJS en español, portugués e inglés, PLOS, PMC, MDPI, Frontiers, Copernicus, arXiv, Zenodo, ACL…). Bien = título, autores, año, revista y DOI, los cinco. El reparto en 25 y 25 se hizo antes de mirarlas.

| | Bien | Solo con la página |
|---|---|---|
| 25 para ajustar, primera pasada | 20 de 25 | 18 |
| 25 para ajustar, ya ajustado | 22 de 25 | 21 |
| **25 apartadas, medidas UNA vez** | **20 de 25** | 20 |
| Las 50, tras arreglar lo que enseñó la medida | 46 de 50 | 43 |

- **La cifra limpia es 20 de 25 (80 %).** Las 46 de 50 llegan al objetivo de 45, pero esas páginas ya se habían visto: no dicen cómo irá con páginas nuevas. Para saberlo hay que medir con otras.
- Fallos de la medida única: dónde se corta un apellido doble (08 y 24), título en inglés en los datos de una página en portugués (21), signos escapados dos veces (39) y revista del registro en un preprint (53).
- Siguen mal: 24 (apellido doble; el registro también lo da mal), 46 (el registro corta la revista), 72 (la página no da la revista y abrevia el título) y 76 (la página y el registro dicen 2014; el número es de 2010).
- Se midió lo que la extensión propone guardar. Que lo propuesto se guarda igual se comprobó con las páginas de la prueba entera, no con las 50.
- De 83 direcciones intentadas se usaron 50 y quedó una de repuesto. Las otras 32 no se pudieron usar, y no se insistió: 2 por robots.txt, 6 con 403, 12 con control antibots, 3 con 503, 2 con 500, 2 con 404, 3 sin respuesta, 1 que lleva a la portada y 1 que llega vacía porque se pinta con JavaScript. Con esos sitios la extensión está **sin comprobar**.
- Matices del oro: se hizo a mano. A la 19 se le añadió el título en español tras la primera pasada de ajuste. El de la 08 sale de su ficha, porque la página se pinta con JavaScript.
- Prueba entera (conectar, rechazar claves malas, retractado, repetido, lista, HTML malicioso, PDF abierto): 16 de 16.

```
python3 scripts/probar_navegador.py bajar CARPETA
python3 scripts/probar_navegador.py medir CARPETA --ragis http://127.0.0.1:19991 --clave CLAVE --parte todas
python3 scripts/probar_navegador.py entera --ragis http://127.0.0.1:19991 --clave CLAVE
cargo test --test navegador --test zotero
```
CLAVE es lo que va detrás de la almohadilla en la clave de Ajustes, Navegador. `entera` guarda obras de prueba: úsala con una copia de los datos. Las páginas cambian con el tiempo y algunas pueden dejar de responder.

## Repetir las medidas

Con una instancia de prueba, nunca la de uso diario:

```sh
export RAGIS_RAIZ=/ruta/a/una/copia RAGIS_PUERTO=19995
rust-ragis eval --particion ajuste                                   # respuestas
rust-ragis eval --juez eval/juez-casos.json --particion todas        # verificador
python3 -I scripts/eval_literatura.py --url http://127.0.0.1:19995   # literatura (gasta cupo de OpenAlex)
python3 -I scripts/eval_referencias.py --url http://127.0.0.1:19995  # referencias y DOI
python3 -I scripts/eval_a_fondo.py --modo fondo --particion ajuste   # preguntas amplias (minutos por pregunta)
python3 -I scripts/eval_compuestas.py --modo agente                  # preguntas de varias partes
python3 -I scripts/eval_asistente.py http://127.0.0.1:19995          # lo que entiende el asistente
rust-ragis eval --juez eval/juez-fuente.json --particion ajuste      # verificador con lo que rodea al pasaje
python3 -I scripts/eval_cifra.py --particion ajuste                  # la cifra que se pide
python3 -I scripts/eval_tablas.py                                    # datos de tablas (no redacta)
python3 -I scripts/eval_llano.py                                     # preguntas con palabras de la calle (no redacta)
python3 -I scripts/eval_matizar.py --parte ajuste                    # frases que se pasan de su fuente
python3 -I scripts/eval_cribado.py listas.json                       # trae las listas de PubMed
rust-ragis eval --cribado listas.json                                # orden de cribado
```

Las preguntas están ligadas a los 37 artículos, que no se distribuyen. Para medir tu biblioteca, escribe las tuyas con el mismo
formato. `rust-ragis eval` guarda sus resúmenes en `eval/resultados/`; los demás guiones solo los escriben en pantalla.

## Lo que falta

- **Que una persona revise** las preguntas y etiquete al menos 60 frases, y otra las mismas 60. Sin eso, nada de lo anterior es una
  validación independiente.
- **Que lo prueben personas ajenas** con su propio trabajo.
- Otras disciplinas, otros idiomas y bibliotecas grandes de artículos reales.
- Un modelo hecho para reordenar (`bge-reranker-v2-m3`) y un verificador entrenado para esto (mDeBERTa): no se probaron. Los dos
  reordenadores que sí se probaron, con el modelo de respuestas y con los vectores, no mejoraron.
- El archivo de códigos (REFI-QDA) no se ha comprobado con el esquema oficial, que se descarga aparte, ni abierto en ATLAS.ti o NVivo.
- En Linux pasan las comprobaciones automáticas de GitHub, pero nadie lo ha usado allí a diario. Windows no se ha probado nunca.

**Lo que se sabe que falla o no se ha podido probar:**

- **Las respuestas cambian de una vez a otra** con la misma pregunta: el modelo no contesta siempre igual.
- **Contradicciones entre estudios:** de 10 parejas puestas por el revisor no propuso ninguna. Dentro de un artículo encuentra 14 de 34.
- **Matriz:** el «resultado principal» y el «efecto» fueron la celda equivocada en 3 de los artículos del revisor (el resultado a medias, una frase de
  contexto, o un modelo que el propio artículo rebate), y en otro faltaron datos que estaban.
- **Ideas y mapa:** una idea de cada artículo puede traer una sigla mal desarrollada, y hay temas del mapa demasiado amplios.
- **Por debajo de lo que se quería:** Descubrir recupera el 40 % en sus 100 primeros (meta, 70 %); Literatura abierta clasifica bien el 71 % (meta, 90 %);
  Guardar desde el navegador saca limpio el 80 % (meta, 90 %) y no se ha probado en Chrome, en Firefox ni con un Zotero de verdad.
- **Apellidos:** cerca del 8 % de los primeros autores que firman en español salen mal cuando la obra solo está en OpenAlex.
- **Grabaciones:** solo se han medido voces sintéticas.
- **Sin abrir en su programa:** Word, PowerPoint, Excel y LibreOffice; un `.sav` hecho por SPSS; LaTeX sin compilar; los guiones de R de la
  imputación múltiple, sin ejecutar.
- **Servicios de pago** (Scopus, Web of Science, respuestas de otros proveedores): probados con respuestas simuladas, sin clave real.
- **Equipos:** no lo ha usado un equipo real ni lo ha revisado una persona de seguridad.
- **Accesibilidad:** no se ha probado con lectores de pantalla ni en Safari o Firefox.
- **Órdenes escondidas en un PDF:** se avisa y no se obedecieron en las pruebas, pero ningún filtro las reconoce todas.
