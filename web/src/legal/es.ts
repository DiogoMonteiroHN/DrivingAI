import type { TextosLegais } from "./tipos";

// ES-ES (a partir del texto base PT-PT). Borrador pendiente de revisión por un abogado.
export const es: TextosLegais = {
  rascunho:
    "Borrador pendiente de revisión por un abogado. Este texto todavía no se ha validado jurídicamente y puede cambiar antes del lanzamiento. Los campos entre [ ] aún no se han rellenado.",
  versao: "Versión {VERSAO} (borrador)",
  marcadores: {
    EMPRESA: "[NOMBRE DE LA EMPRESA]",
    NIF: "[NÚMERO FISCAL]",
    MORADA: "[DOMICILIO SOCIAL]",
    EMAIL: "[CORREO DE CONTACTO]",
    EMAIL_PRIVACIDADE: "[CORREO DE PRIVACIDAD]",
    RAL: "[ENTIDAD DE RESOLUCIÓN ALTERNATIVA DE LITIGIOS]",
  },
  nav: { termos: "Condiciones de uso", privacidade: "Política de privacidad", cookies: "Política de cookies", rotulo: "Documentos legales" },

  termos: {
    titulo: "Condiciones de uso",
    resumo: "Las reglas para usar LapsMate: qué es el servicio, qué puedes y qué no puedes hacer, y tus derechos.",
    secoes: [
      { t: "1. Quiénes somos", p: ["LapsMate es un servicio de {EMPRESA}, número fiscal {NIF}, con domicilio en {MORADA} (\"nosotros\"). Contacto: {EMAIL}."] },
      {
        t: "2. Aceptación",
        p: [
          "Al crear una cuenta, aceptas estas Condiciones y la Política de privacidad. Guardamos en tu cuenta la versión que aceptaste y la fecha.",
          "Si cambiamos algo importante, te avisaremos en la web o por correo antes de que el cambio entre en vigor y te pediremos que aceptes la nueva versión.",
        ],
      },
      {
        t: "3. El servicio",
        p: [
          [
            "Una app para Windows que lee la telemetría que publican los juegos compatibles (hoy, F1 25) y te da indicaciones por voz mientras conduces, con una pantalla en directo que solo funciona en tu PC.",
            "Una web con tus sesiones, vueltas, curva a curva, desafíos, programas de entrenamiento, licencia del piloto, biblioteca de reglajes de la comunidad y, en los planes de pago, el debrief con el ingeniero.",
          ],
          "LapsMate es una herramienta de entrenamiento para simuladores. Las indicaciones son sugerencias: tú eres responsable de tu conducción, de tu equipo y de cumplir las normas de cada juego, servidor o liga.",
          "La app nunca lee ni modifica la memoria de los juegos: solo usa la telemetría que publican.",
          "No estamos afiliados a Formula One Group, la FIA, EA, iRacing, Kunos Simulazioni ni a otros titulares. Los nombres de los juegos solo sirven para indicar compatibilidad.",
        ],
      },
      {
        t: "4. Tu cuenta",
        p: [
          [
            "Tienes que tener al menos 16 años.",
            "De momento, el servicio solo está disponible para quien vive en un país de la Unión Europea o en Brasil.",
            "Los datos que das en el registro tienen que ser verdaderos. La cuenta es personal.",
            "Entras con un enlace enviado a tu correo (no hay contraseña). Eres responsable de mantener seguro el acceso a tu correo.",
          ],
        ],
      },
      {
        t: "5. Planes y pagos",
        p: [
          "El plan gratuito está disponible. Los planes de pago (Pro y Equipo) y los pagos todavía no están abiertos.",
          "Antes de que se abran, estas Condiciones se actualizarán con los precios, la renovación, la cancelación y tu derecho de desistimiento (14 días en la Unión Europea; 7 días en Brasil), y tendrás que aceptarlas antes de pagar.",
        ],
      },
      {
        t: "6. El ingeniero con inteligencia artificial",
        p: [
          "El debrief de la web usa un modelo de inteligencia artificial para responder. Las respuestas se generan automáticamente a partir de los datos de tus sesiones y pueden ser erróneas: comprueba las sugerencias de reglaje en pista antes de fiarte de ellas.",
          "Las indicaciones en pista las dan reglas de la app, a partir de la telemetría, y también pueden equivocarse.",
        ],
      },
      {
        t: "7. Uso aceptable",
        p: [
          "No puedes: usar el servicio para hacer trampas o saltarte las normas de los juegos; intentar acceder a datos de otros usuarios; atacar o sobrecargar el servicio; hacer ingeniería inversa del servicio en la nube; revender el acceso; compartir reglajes, textos o nombres ilegales, ofensivos o de terceros sin derecho.",
        ],
      },
      {
        t: "8. Lo que compartes",
        p: [
          "Los reglajes que compartes en la biblioteca y la tarjeta pública de tu licencia (si la activas) siguen siendo tuyos. Nos das una licencia gratuita para mostrarlos en el servicio, con tu nombre público, mientras estén compartidos.",
          "Puedes retirar un reglaje compartido o hacer privada la licencia en cualquier momento. Quien ya haya copiado los valores de un reglaje los conserva aunque lo retires. Lo que queda público está en la sección 4 de la Política de privacidad.",
        ],
      },
      {
        t: "9. Licencia del piloto",
        p: ["La licencia del piloto y sus indicadores se calculan automáticamente a partir de tus sesiones. Son indicadores de entrenamiento, sin valor oficial en ninguna federación ni competición."],
      },
      {
        t: "10. Software y marca",
        p: ["El código de la app está publicado con la licencia FSL-1.1-ALv2. El nombre LapsMate, el logotipo y la identidad visual son nuestros. El servicio en la nube es nuestro. [POR CONFIRMAR con el abogado: titular de los derechos de autor del código.]", "El trazado real de los circuitos en el mapa procede de OpenStreetMap (© colaboradores de OpenStreetMap) y está disponible bajo la Open Database License (ODbL) 1.0. Los trazados que hemos preparado a partir de él no son nuestros: están bajo la misma licencia y cualquiera puede descargarlos en /dados/pistas-osm.json. Más información en openstreetmap.org/copyright."],
      },
      {
        t: "11. Disponibilidad",
        p: ["Hacemos lo posible para que el servicio esté siempre disponible, pero puede haber interrupciones (mantenimiento, fallos o actualizaciones de los juegos que cambien la telemetría). No controlamos los juegos ni lo que publican."],
      },
      {
        t: "12. Responsabilidad",
        p: ["En la medida en que lo permita la ley, no somos responsables de resultados en carreras, pérdidas de puntos o ratings en los juegos, sanciones de terceros ni daños indirectos. Nada de estas Condiciones limita los derechos que la ley te da como consumidor."],
      },
      {
        t: "13. Fin de la cuenta",
        p: [
          "Puedes eliminar tu cuenta en cualquier momento en la web, en Mi plan → Eliminar la cuenta, o pedírnoslo por correo a {EMAIL_PRIVACIDADE}. Si tienes una suscripción, se cancela en ese momento, sin más cobros y sin reembolso automático del tiempo ya pagado.",
          "Podemos suspender o cerrar cuentas que incumplan estas Condiciones, avisándote cuando sea posible.",
        ],
      },
      {
        t: "14. Ley aplicable y litigios",
        p: [
          "Estas Condiciones se rigen por la ley portuguesa, sin perjuicio de las normas que te protegen como consumidor en el país donde vives.",
          "En caso de litigio de consumo, puedes acudir a una entidad de resolución alternativa de litigios: {RAL}.",
          [
            "En España: las juntas arbitrales de consumo.",
            "En Portugal: el Libro de Reclamaciones Electrónico (www.livroreclamacoes.pt) y www.consumidor.gov.pt.",
            "En Brasil: consumidor.gov.br y el Procon de tu estado.",
          ],
        ],
      },
    ],
  },

  privacidade: {
    titulo: "Política de privacidad",
    resumo: "Qué datos guardamos, para qué, quién los ve, durante cuánto tiempo y cómo ejerces tus derechos.",
    secoes: [
      { t: "1. Responsable del tratamiento", p: ["{EMPRESA}, número fiscal {NIF}, {MORADA}. Contacto de privacidad: {EMAIL_PRIVACIDADE}."] },
      {
        t: "2. Qué datos guardamos",
        p: [
          [
            "Cuenta: tu correo (para entrar con un enlace), nombre, apellido, fecha de nacimiento (para confirmar que tienes 16 años; no se puede cambiar después), nombre público, idioma, dirección (país, calle, número, complemento, código postal, localidad y provincia) y la versión y la fecha en que aceptaste las Condiciones y la Política de privacidad. La dirección sirve para confirmar que estás en un país donde el servicio está disponible. [POR CONFIRMAR con el abogado: finalidad de la dirección completa (calle y número).]",
            "Invitaciones: tu código de invitación y, si creaste la cuenta con el enlace de otro piloto, quién te invitó. La invitación queda registrada al crear la cuenta con ese enlace. Quien invita solo ve cuántos pilotos han creado una cuenta con su enlace, nunca quiénes (aunque, si solo se lo envió a una persona, puede deducirlo).",
            "Beta cerrada (solo si te apuntas): los juegos que elegiste, el texto opcional de la inscripción, la fecha del consentimiento, la decisión (y hasta cuándo) y las opiniones que envíes. Sirve para elegir a los pilotos de la beta y mejorar el producto; la base jurídica es tu consentimiento. Solo lo ve el Super Admin. Si no eres aceptado o la beta termina, la inscripción se guarda hasta que salgas o borres la cuenta. Al salir de la beta se borran la inscripción y las opiniones. También guardamos un registro de cada decisión (tu nombre público, la decisión y la fecha), para saber quién dio el acceso a las funciones de pago; se borra con la cuenta. Nunca usamos tus opiniones públicamente sin pedirte otra autorización. [POR CONFIRMAR con el abogado: base jurídica y plazos de la beta y de las opiniones.]",
            "Valoración de LapsMate (solo si valoras; la pedimos 30 días después de la primera sesión enviada): las estrellas, la frase opcional, los números de tu mejora calculados a partir de tus vueltas (juego, circuito, coche, condición, la mejor vuelta de la primera semana y la mejor de siempre), las fechas, si autorizaste mostrarla en la web y la fecha de esa autorización, y si nuestro equipo la publicó o no (con la fecha). Guardamos también cuándo eliges \"Ahora no\" y cuántas veces. La media de todas las valoraciones se publica, sin nombres. Si retiras la autorización, la valoración sale de la web enseguida; se borra con la cuenta. [A CONFIRMAR con el jurista: plazos e información sobre valoraciones.]",
            "Sesiones enviadas por la app, si vinculas la cuenta: juego, circuito, coche, tipo de sesión y condiciones; por vuelta, los tiempos, los sectores, si es válida, los microsectores y la trazada; un archivo por vuelta con la distancia, el tiempo, la velocidad, el acelerador, el freno, el volante y la marcha; medidas por curva; el reglaje del coche; y un resumen de la sesión (kilómetros, incidentes, contactos, salidas de pista, accidentes, sanciones, vueltas anuladas y número de rivales).",
            "Clips de los mejores momentos (solo si los activas en la app; están desactivados por defecto): vídeos cortos (unos 15 a 20 segundos, 720p, sin sonido) solo de la ventana del juego, grabados cuando la telemetría detecta un buen momento (vuelta récord, mejor curva), con el tipo de momento, la duración, el tamaño, la fecha y si es favorito. Nunca la pantalla entera, otras ventanas ni el sonido. Se quedan primero en tu PC; con la app vinculada a la cuenta, después de la sesión pasan a tu espacio privado en la nube y salen del PC. Solo tú los ves (ni los compañeros de equipo); compartir todavía no existe. [A CONFIRMAR con el jurista: base legal e información sobre imágenes de otros pilotos que aparezcan en el juego.]",
            "Preferencias del ingeniero (cuándo y cómo habla) y los PC vinculados a la cuenta (país aproximado, versión de la app y fecha).",
            "Debrief: los mensajes que escribes al ingeniero, sus respuestas y las decisiones acordadas.",
            "Peticiones de un idioma nuevo: el idioma, el país y el comentario que dejes.",
            "Calculado a partir de tus sesiones: la licencia del piloto y el historial de puntos, el progreso, los desafíos y los avisos del panel. También las valoraciones y copias de reglajes de la biblioteca y el uso de la voz generada (caracteres por día, para medir costes).",
            "Informes de errores de la app: un identificador aleatorio del PC, la versión de la app y del sistema, el tipo y el mensaje del error, la descripción que escribas y el registro técnico de los últimos minutos, limpios de datos personales antes del envío. Se envían automáticamente; todavía no hay opción para desactivarlos (si no quieres enviarlos, escríbenos).",
            "Protección contra abusos: para limitar peticiones, usamos la IP y el correo solo en forma de un código irreversible (hash con una clave secreta y la fecha del día), que se borra en un máximo de 3 días. Nuestros proveedores (Supabase, Vercel, Cloudflare) registran la IP en sus registros técnicos durante [PLAZO POR CONFIRMAR].",
          ],
          "No grabamos tu voz. No tenemos contraseñas. Los pagos los gestiona Stripe (ver arriba): nunca vemos ni guardamos los datos de la tarjeta. Píxeles de publicidad y medición solo con tu consentimiento (ver la Política de cookies).",
        ],
      },
      {
        t: "3. Para qué los usamos y con qué base jurídica",
        p: [
          [
            "Prestar el servicio (cuenta, análisis de las sesiones, voz del ingeniero, debrief, licencia, equipo, biblioteca de reglajes): ejecución del contrato (RGPD, art. 6.1.b; en Brasil, LGPD, art. 7, V).",
            "Confirmar la edad y el país: ejecución del contrato y cumplimiento de obligaciones legales.",
            "Seguridad, prevención de abusos y corrección de errores de la app: interés legítimo (RGPD, art. 6.1.f; en Brasil, LGPD, art. 7, IX).",
            "Publicar tu valoración en la web: tu consentimiento, dado aparte y que puedes retirar cuando quieras (RGPD, art. 6.1.a; en Brasil, LGPD, art. 7, I). Sin él, la valoración solo cuenta para la media.",
          ],
          "No hacemos publicidad personalizada ni vendemos datos.",
        ],
      },
      {
        t: "4. Quién ve tus datos",
        p: [
          [
            "Tú.",
            "Compañeros de equipo: mientras estéis en el mismo equipo, ven tu nombre público, tus sesiones, vueltas, telemetría, curvas y progreso desde que estáis juntos. Nunca tu nombre real.",
            "Quien ha iniciado sesión: las vueltas que abras para estudiar (el circuito, el coche, la condición, el tiempo y la telemetría de esa vuelta: velocidad, pedales, volante y marchas), con tu nombre público; nunca el reglaje, el combustible, los flashbacks ni tus otras vueltas. Puedes cerrarlas en cualquier momento.",
            "Cualquier persona, incluso sin cuenta: los reglajes que compartas en la biblioteca (los valores del reglaje, el juego, el coche, el circuito, la condición, la temperatura, el tipo, el tiempo de la vuelta, las valoraciones y las copias, con tu nombre público) y, si haces pública la licencia, tu nombre público, el nivel, los puntos y los indicadores. En tu página pública y en las clasificaciones, solo lo que actives en \"Página pública\" (todo desactivado por defecto): la mejor y/o la última vuelta en cada circuito, con la condición, las fechas, la licencia y el país. En la página de valoraciones, solo si lo autorizas aparte y después de que nuestro equipo la lea: tu nombre público, las estrellas, la frase, los números de tu mejora (circuito, condición y los dos tiempos) y el mes de la autorización. Los buscadores pueden guardar copias durante un tiempo después de que la valoración salga de la web.",
            "Nuestro equipo de administración, solo en lo necesario para el servicio, con verificación en dos pasos obligatoria.",
          ],
          "Proveedores que tratan datos por cuenta nuestra:",
          [
            "Supabase: base de datos, autenticación y envío de los correos con el enlace de acceso. [POR CONFIRMAR: proveedor de envío de correos, si pasamos a usar uno propio.]",
            "Vercel: alojamiento de la web.",
            "Cloudflare (Turnstile): verificación antibots en las páginas de entrar y de registro; recibe datos técnicos de tu navegador.",
            "komoot (Photon): recibe solo el código postal y la localidad, para validar la dirección en la Unión Europea.",
            "ViaCEP: recibe solo el CEP, para validar la dirección en Brasil.",
            "Anthropic: genera las respuestas del debrief; recibe los datos de la sesión, las decisiones de debriefs anteriores en el mismo circuito, el estado de tus programas de entrenamiento (con fechas) y la conversación, sin tu nombre ni tu correo.",
            "ElevenLabs: genera la voz del ingeniero (en los planes de pago); recibe solo el texto que hay que decir.",
            "Stripe: gestiona los pagos de las suscripciones (de momento solo en modo de prueba, sin cobros); recibe tu correo, el país y lo que escribas en el pago (nombre, dirección de facturación, tarjeta y el número de identificación fiscal, si lo indicas). Nosotros no vemos el número de la tarjeta: solo guardamos el plan, el estado, las fechas y los identificadores de Stripe.",
            "Meta Platforms Ireland, Google Ireland y TikTok Technology Limited: los que estén activados reciben, solo si aceptas los píxeles en el banner de cookies, la dirección de la página pública visitada, datos técnicos del navegador y la IP, para medir nuestros anuncios (ver la Política de cookies). Desactivados por defecto. [POR CONFIRMAR con el abogado: corresponsabilidad y transferencias fuera de la UE.]",
            "El proveedor de tu navegador (por ejemplo, Google en Chrome), si usas el micrófono en el debrief: es el navegador quien convierte tu voz en texto, y puede enviarla a su proveedor. Nosotros solo recibimos el texto que decidas enviar.",
          ],
          "Algunos de estos proveedores pueden tratar datos fuera del Espacio Económico Europeo; en esos casos se aplican las garantías previstas en el RGPD (decisiones de adecuación o cláusulas contractuales tipo). [POR CONFIRMAR: contrato de encargo de tratamiento y garantías de cada proveedor.]",
        ],
      },
      {
        t: "5. Durante cuánto tiempo",
        p: [
          [
            "Cuenta, sesiones y debrief: mientras exista la cuenta.",
            "Clips: hasta que los borres o borres la cuenta. Cuando el espacio de tu plan se llena, dejamos de guardar clips nuevos y no borramos ninguno automáticamente. [A CONFIRMAR con el jurista: plazo máximo de conservación de los clips.]",
            "Informes de errores de la app: 90 días.",
            "Códigos de protección contra abusos (IP y correo en hash): hasta 3 días.",
            "El audio de las respuestas del ingeniero se guarda sin ninguna identificación tuya, para no generarlo dos veces; no se borra cuando borras la cuenta. [PLAZO POR CONFIRMAR]",
          ],
          "Cuando eliminas la cuenta en la web, borramos en ese momento la cuenta, el perfil, las sesiones, los archivos de las vueltas, los clips y el resto de tus datos; los equipos de los que eres dueño pasan a otro miembro (o se eliminan, si no queda nadie más). Si lo pides por correo, lo hacemos en el plazo de un mes. Solo se conserva lo que la ley nos obliga a guardar: las facturas de las suscripciones, en Stripe, durante el plazo legal [PLAZO POR CONFIRMAR con el contable]. Las copias de seguridad de nuestro proveedor pueden contener aún los datos durante [PLAZO POR CONFIRMAR], sin usarse.",
        ],
      },
      {
        t: "6. Tus derechos",
        p: [
          "Tienes derecho de acceso, rectificación, supresión, portabilidad (recibir tus datos en un formato común), limitación y oposición. Para cualquiera de ellos, escribe a {EMAIL_PRIVACIDADE}; respondemos en el plazo de un mes.",
          "En la web ya puedes: hacer pública o privada la licencia, retirar reglajes compartidos, retirar peticiones de idioma, desvincular PC, ver, descargar y borrar tus clips, exportar tus datos (en Mi plan → Exportar mis datos), corregir el nombre, los apellidos, el nombre público y la dirección (en Mi plan → Mi perfil) y eliminar la cuenta. Para corregir la fecha de nacimiento o cambiar el país de la dirección, escríbenos.",
          "Puedes reclamar ante la autoridad de protección de datos: en España, la AEPD (www.aepd.es); en Portugal, la CNPD (www.cnpd.pt); en otro país de la Unión Europea, la de tu país; en Brasil, la ANPD (www.gov.br/anpd).",
        ],
      },
      {
        t: "7. Seguridad",
        p: ["Conexiones cifradas, acceso sin contraseña (enlace por correo), verificación en dos pasos obligatoria en la administración, y reglas en la base de datos que impiden que cada cuenta vea los datos de las demás, salvo lo descrito en la sección 4."],
      },
      { t: "8. Menores", p: ["El servicio es solo para personas de 16 años o más. Pedimos la fecha de nacimiento en el registro y no dejamos crear una cuenta por debajo de los 16 años."] },
      { t: "9. Cambios", p: ["Si cambiamos esta política de forma importante, te avisaremos en la web o por correo antes de que el cambio entre en vigor."] },
    ],
  },

  cookies: {
    titulo: "Política de cookies",
    resumo: "Las cookies y el almacenamiento que usa la web. Las necesarias funcionan siempre; los píxeles de publicidad y medición, solo con tu consentimiento.",
    secoes: [
      {
        t: "1. Qué usamos",
        p: [
          "Estas cookies y este almacenamiento son necesarios para que la web funcione, por eso no necesitan tu consentimiento:",
          [
            "Sesión (cookies \"sb-…\"): mantienen tu sesión iniciada después de entrar. Duran hasta que salgas o, como máximo, 400 días.",
            "Idioma (\"lapsmate-lingua\"): recuerda el idioma de la última página que abriste. Dura 1 año.",
            "Tema (\"lapsmate-tema\"): recuerda si elegiste el tema claro u oscuro. Dura 1 año.",
            "Almacenamiento local del navegador: recuerda si plegaste la barra lateral del panel y si activaste \"leer en voz alta\" en el debrief. Se queda en tu navegador hasta que lo borres.",
            "Cloudflare Turnstile: en las páginas de entrar y de registro, la verificación antibots de Cloudflare puede usar cookies o datos técnicos del navegador para distinguir personas de programas automáticos.",
            "Elección sobre los píxeles (\"lapsmate-consentimento\"): recuerda si aceptaste o rechazaste los píxeles de la sección 2. Guarda también qué píxeles estaban activos cuando aceptaste. Dura 6 meses; después, o si activamos un píxel nuevo, volvemos a preguntar.",
          ],
        ],
      },
      {
        t: "2. Píxeles de publicidad y medición (solo con consentimiento)",
        p: [
          "Están desactivados por defecto y solo se cargan si aceptas en el banner, que tiene «Aceptar» y «Rechazar» con el mismo peso. Aunque los aceptes, solo cuentan visitas en las páginas públicas (inicio, registro y textos legales), nunca en las páginas de tu cuenta. Puedes cambiar tu elección en cualquier momento en esta página; si rechazas, dejan de funcionar al momento y borramos sus cookies en esta web. [POR CONFIRMAR con el abogado: una sola elección para publicidad y medición, en lugar de una por finalidad.]",
          [
            "Píxel de Meta (Meta Platforms Ireland), si está activado: mide las visitas que llegan desde nuestros anuncios en Facebook e Instagram. Cookies \"_fbp\" y \"_fbc\" (hasta 90 días).",
            "Etiqueta de Google (Google Ireland), si está activada: mide las visitas que llegan desde nuestros anuncios en Google y cuenta las visitas a las páginas. Cookies \"_ga\" y \"_ga_…\" (hasta 2 años) y \"_gcl_…\" (hasta 90 días).",
            "Píxel de TikTok (TikTok Technology Limited, Irlanda), si está activado: mide las visitas que llegan desde nuestros anuncios en TikTok. Cookies \"_ttp\", \"_tt_enable_cookie\" y \"ttcsid…\" (hasta 13 meses [POR CONFIRMAR]) y almacenamiento local del navegador.",
            "Qué reciben: la dirección de la página pública visitada (Google sin parámetros; Meta y TikTok leen la dirección completa), datos técnicos del navegador y la IP, que tratan también según sus propias políticas. No les enviamos tu correo ni datos de la cuenta. [POR CONFIRMAR con el abogado: plazos de las cookies y transferencias fuera de la UE.]",
          ],
        ],
      },
      {
        t: "3. Cómo controlarlas",
        p: ["Puedes borrar las cookies y el almacenamiento local en la configuración de tu navegador. Si borras las cookies de sesión, tendrás que volver a entrar."],
      },
    ],
  },
};
