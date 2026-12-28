//! Reconocer por su forma, sin modelo, a quién y qué sitios nombra una transcripción. Se queda con lo dudoso: es la
//! persona quien quita de la lista lo que sobra, y un nombre que no se propone se queda en el texto.
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// Nombres de pila frecuentes en español, portugués e inglés, sin tildes. Solo hacen falta al empezar una frase, donde
/// cualquier palabra lleva mayúscula. Faltan a propósito los que también son temas de estudio: Soledad, Esperanza, Paz…
const DE_PILA: &str = " abel abigail abraham abril ada adan adela adelaida adelina adolfo adrian adriana agostina agustin agustina aida ainhoa aitor alan alba alberto aldo alejandra alejandro alex alexandra alexis alfonso alfredo alicia alirio alma alonso alvaro amalia amanda amelia amparo ana anabel andrea andres ane angel angela angeles angelica angie anibal anita anselmo anthony antonella antonia antonio araceli ariel armando arturo asier atenea augusto aurelia aurelio aurora axel barbara bautista beatriz begona belen benedito benito benjamin bernarda bernardo berta betty blanca boris brenda brian brunela bruno camila camilo candela candelaria carina carla carles carlos carlota carmela carmelo carmen carolina catalina catherine cecilia celia celina cesar charles christian cintia ciro clara claudia claudio concepcion constanza cristian cristina cristobal dalia damian daniel daniela dante dario david debora delfina delia denisse diana diego domingo dora doris edgar edgardo edison edith edmundo eduardo efrain elena eliana elias elisa elizabeth eloisa elsa elvira emilia emiliano emilio emma enrique enzo erica erika ernesto esteban estela ester esther eugenia eugenio eulalia eva evaristo evelyn ezequiel fabian fabiana fabio fabiola facundo fanny fatima fausto federico felipe felisa felix fermin fernanda fernando ferran fidel florencia francesc francisca francisco franco gabriel gabriela gaston gemma genoveva george gerardo german gilberto gilda gisela gladis gladys gonzalo gorka graciela gregorio griselda guadalupe guillermina guillermo gustavo hector helena henry herminia hernan hernando hilda horacio hugo humberto idoia ignacia ignacio iker inaki ines ingrid inmaculada irene irina iris irma isaac isabel isidro ismael itziar ivan ivette ivonne jacinto jaime jairo james janeth jaume javier jazmin jennifer jeronimo jessica jesus jhon jimena joan joao joaquin joel johana johanna john jon jordi jorge jose josefa josefina josep juan juana juanita judith julia julian juliana julieta julio karen karina karla katherine katia kevin koldo laura lautaro leandro leidy leire leonardo leonel leonor leopoldo leticia lidia lilia liliana lina linda lisandro lizbeth lizeth lluis lola lorena lorenzo lourdes lucas lucia luciana luciano lucila lucio lucrecia luis luisa luisana luisina magali magdalena maite malena manuel manuela marc marcela marcelo marcia marco marcos margaret margarita maria mariana marianela mariano maribel maricarmen maricela marie mariela mariluz marilyn marina mario marisa marisela marisol marlene marta martha martin martina maruxa mary mateo matias matilde maura mauricio maximiliano maximo mayra melina melisa melissa merce merced mercedes micaela michael miguel mikel milena mirella miren mireya miriam mirna mirta moises monica monserrat montse montserrat moraima morena nadia nahir nahuel nancy natalia nayeli nelida nelly nelson nerea nerina nestor nicolas nicolasa nicole nilda noel noelia noemi nora norberto norka norma nubia nuria octavio odalys ofelia olga omaira omar oriol orlando oscar osvaldo pablo paloma pamela paola pascual patricia patricio paul paula paulina paulo pedro perla petrona piedad pilar quique rafael rafaela ramiro ramon ramona raquel raul rebeca regina reinaldo renata renato rene renzo ricardo richard rigoberto rita robert roberto rocio rodolfo rodrigo rogelio rolando romina romulo roque rosa rosalba rosalia rosana rosario rosaura roser rosina roxana ruben ruperto ruth salome salvador samuel sandra santiago santos sara saul sebastian selene selva sergio severo sheila silvana silverio silvia silvina simon sindy sofia sonia stella susana tadeo tamara tania tatiana telma teodoro teofilo teresa teresita thiago thomas tirso tomas trinidad ulises unai uriel valentin valentina valeria vanesa vera veronica vicenta vicente victor victoria vilma violeta virginia viviana vladimir walter wendy wilfredo wilmer wilson xabier xavier ximena xiomara yadira yamila yamile yaneth yanina yesica yesid yolanda yuliana yuri zaira zenaida zoila zoraida zulema zulma ";

/// Lo que encabeza una intervención sin ser nadie: «Entrevistadora:», «P:», «Pregunta 3:».
const NO_ES_NADIE: &str = " entrevistador entrevistadora entrevistado entrevistada entrevista moderador moderadora pregunta respuesta participante informante investigador investigadora hablante persona sujeto caso nota notas fecha hora lugar tema temas resumen contexto duracion transcripcion observacion observaciones comentario comentarios edad sexo genero ocupacion codigo grupo sesion parte titulo guion consigna diario memo interviewer interviewee speaker question answer moderator participant date place note notes topic audio silencio risas todos todas ambos varios ejemplo importante ";

/// Nombres de pila que también son temas, cosas o apellidos: solo valen donde ya se sabe que se está leyendo un nombre.
const TAMBIEN_DE_PILA: &str = " america asuncion celeste consuelo dios dolores encarnacion enric esperanza flor gloria luz ma milagros neus nieves pau paz pere roman ruby soledad ";

/// ¿Puede ser un nombre de pila, dentro del nombre de alguien? «Soledad» también.
pub fn puede_ser_de_pila(n: &str) -> bool {
    es_de_pila(n) || en(TAMBIEN_DE_PILA, n)
}

/// ¿Es un nombre de pila corriente? «Marta» sí; «García», no.
pub fn es_de_pila(n: &str) -> bool {
    en(DE_PILA, n)
}

fn llano(t: &str) -> String {
    crate::texto::normalizar(t)
}

fn en(lista: &str, palabra: &str) -> bool {
    lista.contains(&format!(" {} ", llano(palabra)))
}

/// (lo que sale en el texto, persona | centro | lugar)
pub fn por_su_forma(texto: &str) -> Vec<(String, &'static str)> {
    static CENTRO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b((?i:hospital|cl[ií]nica|sanatorio|residencia|geri[aá]trico|hogar|centro|polic[ií]nica|policl[ií]nica|mutualista|escuela|colegio|liceo|instituto|universidad|facultad|parroquia|iglesia|club|fundaci[oó]n|asociaci[oó]n|peña)(?: (?:de d[ií]a|de jubilados|de salud|geri[aá]trico))?(?: (?:de |del |de la |de los )?(?:\p{Lu}[\p{L}’'.-]*|\d{1,4})){1,5})").unwrap()
    });
    static LUGAR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i:\b(?:calle|avenida|av\.|avda\.?|plaza|barrio|villa|pueblo de|ciudad de|departamento de|provincia de|viv\p{L}+ en|nac\p{L}+ en|cri[eé]\p{L}* en|mud\p{L}+ a|v(?:engo|ine|ino|enimos) de|jubil\p{L}+ en))\s+((?:(?i:el|la|los|las) )?\p{Lu}[\p{L}’'-]+(?: (?:de |del |de la )?\p{Lu}[\p{L}’'-]+){0,3})").unwrap()
    });
    // «Rosalía Quintana:», «EVARISTO:», «- Marta (72):»
    static HABLA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[\s\-–—•*_\[(]*(\p{Lu}[\p{L}’'.-]+(?: (?:de |del |de la )?\p{Lu}[\p{L}’'.-]*){0,4})[\s\])*_]*(?:\([^)\n]{1,40}\))?[\s*_]*:").unwrap());
    // en mitad de una frase
    static DENTRO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-záéíóúñü,;)] [«“(]?(\p{Lu}[\p{Ll}’'-]+(?: (?:de |del |de la |y )?\p{Lu}[\p{Ll}’'-]+){0,4})").unwrap());
    static TRATO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i:\b(?:nombre(?: y apellidos?)?:|me llamo|se llama|se llamaba|soy|don|doña|dr\.?|dra\.?|doctor|doctora|señor|señora|sr\.?|sra\.?|mi (?:hijo|hija|esposo|esposa|marido|mujer|hermano|hermana|nieto|nieta|madre|padre|mamá|papá|amigo|amiga|vecino|vecina)))\s+(\p{Lu}[\p{Ll}’'-]+(?: \p{Lu}[\p{Ll}’'-]+){0,3})").unwrap()
    });
    // al empezar una frase: vale si es un nombre de pila
    static EMPIEZA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)(?:^|[.!?…:]["”»)]*\s+|[«“"(¿¡—–-]\s?)(\p{Lu}[\p{L}’'-]+)((?: (?:de |del |de la |y )?\p{Lu}[\p{L}’'-]+){0,4})"#).unwrap());
    let todos = |r: &Regex| r.captures_iter(texto).map(|c| c[1].trim_end_matches(['.', '-']).to_string()).collect::<Vec<_>>();
    let sitios: Vec<(String, &'static str)> = todos(&CENTRO).into_iter().map(|x| (x, "centro")).chain(todos(&LUGAR).into_iter().map(|x| (x, "lugar"))).collect();
    let habla = todos(&HABLA).into_iter().filter(|x| !x.split(' ').any(|p| en(NO_ES_NADIE, p)));
    let empieza = EMPIEZA.captures_iter(texto).filter(|c| en(DE_PILA, &c[1])).map(|c| format!("{}{}", &c[1], &c[2]));
    let personas: BTreeSet<String> = habla.chain(todos(&DENTRO)).chain(todos(&TRATO)).chain(empieza).filter(|x| x.chars().count() > 2).collect();
    // «Hospital San Jacinto» no es una persona, ni «Rivera» si solo sale en «calle Rivera»
    let de_un_sitio = |x: &String| {
        let en_sitios: usize = sitios.iter().map(|(s, _)| s).collect::<BTreeSet<_>>().iter().filter(|s| s.contains(x.as_str())).map(|s| super::propios::veces(texto, s).len()).sum();
        en_sitios > 0 && en_sitios >= super::propios::veces(texto, x).len()
    };
    let personas: Vec<String> = personas.into_iter().filter(|x| !de_un_sitio(x)).collect();
    let mut v: Vec<(String, &'static str)> = sitios.into_iter().chain(personas.into_iter().map(|x| (x, "persona"))).collect();
    v.sort();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

/// Las otras maneras en que sale escrito un nombre en el texto: «ROSALÍA», «Rosalia».
pub fn escrito_tambien(texto: &str, nombre: &str) -> Vec<String> {
    let suyo = llano(nombre);
    let palabras: BTreeSet<&str> = texto.split(|c: char| !(c.is_alphanumeric() || "’'-".contains(c))).filter(|w| w.starts_with(char::is_uppercase) && *w != nombre && llano(w) == suyo).collect();
    palabras.into_iter().map(String::from).collect()
}
