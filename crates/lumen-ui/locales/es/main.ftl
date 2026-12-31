# Textos de la interfaz de Lumen3D en español (PRD-3 §8: segundo idioma de la interfaz, M4).
# Mismos identificadores y variables que en-US/main.ftl (lo comprueba una prueba). Los números llegan ya formateados.
# Trato de «tú», español neutro.

## Panel: lección
guided-steps = Pasos guiados (desactivado = exploración libre)
step-of = Paso { $k } de { $n }
previous = Anterior
next = Siguiente
parameters = Parámetros
param-keys-hint = Las teclas [ y ] cambian este valor; P elige otro
wait-click = Siguiente paso cuando selecciones { $what } (haz clic o pulsa Tab).
wait-param = Siguiente paso cuando cambies { $name }.
wait-seconds = Siguiente paso tras { $seconds } s de simulación.
selected-idea = Idea seleccionada
click-a-node = Haz clic en un nodo para ver de dónde viene.
why = ¿Por qué?

## Panel: simulación
waves = Ondas
simulation = Simulación
run = Ejecutar
pause = Pausa
step = Paso
reset = Reiniciar
add-ball = + Bola
add-crate = + Caja
ball-name = Bola { $n }
crate-name = Caja { $n }
grade-verified = Ingeniería verificada
grade-preview = Vista previa simplificada
physics-grade = Calidad de la física: { $grade }
physics-grade-solver = Calidad de la física: { $grade } · solucionador: { $solver }
numbers-source = De dónde salen los números
timeline = línea de tiempo: t = { $t } s (se guardan los últimos { $span } s)

## Panel: datos
surface = Superficie
data-landscape = Paisaje de datos
hover-point = Pasa el cursor sobre un punto o tócalo para ver sus valores.

## Panel: salida y pantalla
screenshot = Captura (PNG)
save-session = Guardar sesión
save-session-hint = Escribe { $path } con tus valores de parámetros e interruptores
saved = Guardado: { $path }
save-failed = No se pudo guardar { $path }: { $error }
export-bundle = Exportar paquete (.lumen)
export-bundle-hint = Escribe { $path }: esta sesión y sus datos en un solo archivo para compartir, firmado con tu clave de autor
bundle-author = Autor
bundle-author-hint = tu nombre
bundle-exported = Exportado { $path } (sin firmar)
bundle-exported-signed = Exportado { $path }, firmado por { $author }
bundle-export-failed = No se pudo exportar { $path }: { $error }
bundle-trusted = Firmado por { $author } (de confianza)
bundle-unsigned = Modo restringido: este paquete no está firmado. Los solucionadores externos están desactivados y sus datos solo provienen del propio paquete.
bundle-unknown-author = Modo restringido: firmado por { $author }, en quien aún no confías. Los solucionadores externos están desactivados y sus datos solo provienen del propio paquete.
trust-author = Confiar en { $author }
trust-author-hint = Añade su clave ({ $key }…) a tus autores de confianza y vuelve a abrir el paquete por completo
author-trusted = Ahora confías en { $author }
trust-failed = No se pudo guardar tu lista de autores de confianza: { $error }
export-video = Exportar vídeo (.mp4)
export-video-hint = Escribe { $path }: los pasos guiados narrados con la voz de tu ordenador, con subtítulos (necesita ffmpeg)
video-progress = Exportando vídeo: fotograma { $i } de { $n }
video-done = Exportado { $path } ({ $seconds } s, narrado, con subtítulos)
video-done-silent = Exportado { $path } ({ $seconds } s, con subtítulos; no se encontró una voz del sistema, así que no tiene sonido)
video-failed = No se pudo exportar { $path }: { $error }
video-busy = Ya se está exportando un vídeo
video-no-ffmpeg = ffmpeg no está instalado. Instálalo (macOS: brew install ffmpeg; Windows: winget install ffmpeg; Linux: tu gestor de paquetes) y vuelve a exportar.
screenshot-saved = Captura guardada: { $path }
screenshot-failed = Falló la captura: { $error }
display = Pantalla
text-size = tamaño del texto
high-contrast = Alto contraste
reduced-motion = Movimiento reducido (empezar en pausa)
latency = De la entrada al fotograma: mediana { $p50 } ms, p99 { $p99 } ms en { $n } fotogramas con entrada (objetivo 16 ms)
latency-none = De la entrada al fotograma: aún no se ha medido ninguna entrada
language = Idioma (language)

## Panel: interruptores físicos
world-switches = Interruptores del mundo
selected-object = Objeto seleccionado
click-an-object = Haz clic en un objeto para seleccionarlo.
sw-simulate = Simular (desactivado = congelado)
sw-gravity = Gravedad
sw-drag = Resistencia del aire
sw-damping = Amortiguamiento
sw-rotation = Rotación
sw-gyroscopic = Par giroscópico
sw-external = Fuerzas externas (lanzamientos)
sw-collisions = Colisiones
sw-em = Electromagnetismo
gravity-slider = gravedad m/s²
magnetic-slider = campo magnético By (T)
electric-slider = campo eléctrico Ex (V/m)
bounciness = rebote
friction = rozamiento
charge = carga (C)
linear-damping = amortiguamiento lineal
mass-readout = masa { $kg } kg
position-readout = posición ({ $x }, { $y }, { $z }) m
speed-readout = rapidez { $v } m/s

## Lecturas de ondas y óptica
wave-string = Modo { $mode }: longitud de onda 2L/n = { $lambda } m, frecuencia n·c/(2L) = { $f } Hz, { $nodes } nodo(s) entre los extremos
wave-fringes = Separación de franjas λL/d = { $spacing } mm (λ = { $lambda } nm, d = { $d } mm, L = { $screen } m)
wave-tir = θ1 = { $angle }° supera el ángulo crítico { $critical }°: reflexión total interna
wave-snell = Snell: { $n1 } sen { $angle }° = { $n2 } sen θ2, así que θ2 = { $out }°
total-internal-reflection = reflexión total interna

## Etiquetas de confianza y fuentes («¿Por qué?»)
trust-sourced = Con fuente
trust-template = Plantilla
trust-assumed = Supuesto
trust-ai = Generado por IA, verifícalo
trust-ocr = De OCR de un escaneo, contrástalo con la página
why-none = No hay fuente registrada para este elemento.
why-template = Un valor por defecto de la plantilla, no del documento.
why-assumed = Supuesto por el generador; el documento no lo indica.
why-no-passage = No hay pasaje registrado.
loc-line = línea { $line }
loc-line-path = línea { $line } ({ $path })
loc-page = página { $n }
loc-file-line = { $file }, línea { $line }
loc-cell = celda { $idx }, línea { $line }
loc-row = fila { $row }
loc-row-col = fila { $row }, columna { $col }

## Paisajes de datos
plot-it = Graficar
back-to-map = Volver al mapa
plot-summary = { $latex } con sus variables de 0.05 a 4; resultado de { $lo } a { $hi }
not-plottable = No se puede graficar aquí: tiene { $n } variables libres (se pueden graficar una o dos)
surface-summary = { $latex } en x, y dentro de [-2, 2]; z de { $lo } a { $hi }
landscape-summary = { $used } de { $total } filas{ $bins }: a lo ancho = { $x }, arriba = { $y }, al fondo = { $z }{ $colour }
landscape-bins = { " " }en { $n } intervalos
landscape-colour = , color = { $name }
log-axis = { $name } (log)
row-info = { $source } fila { $row } (línea { $line }): { $values }
bin-info = { $n } filas aquí; p. ej. { $source } fila { $row } (línea { $line }): { $values }
need-3-columns = { $source }: un paisaje de datos necesita 3 columnas numéricas y se encontraron { $n }
no-finite-values = { $latex } no tiene valores finitos en [-2, 2]²

## Abrir documentos
open-button = Abrir…
open-hint = Abre un PDF, Word, PowerPoint, Markdown, CSV, paquete .lumen o archivo de sesión (Cmd+O). También puedes soltar un archivo en la ventana.
open-failed = No se pudo abrir { $path }: { $error }
drop-to-open = Suelta para abrir
offer-heading = No está claro qué simulación encaja con este documento. Elige una:
arch-mechanics = Mecánica
arch-waves = Ondas y óptica
arch-data = Paisaje de datos
arch-concept-map = Mapa conceptual

## Ayuda
help-mouse = Arrastra en un espacio vacío: girar · Mayús/arrastre derecho o dos dedos: desplazar · Pellizco o rueda: zoom
    Clic: seleccionar · Arrastra un objeto: moverlo o lanzarlo · Rueda sobre el objeto seleccionado: cambiar su parámetro
help-touch = Táctil: un dedo gira la vista, mueve o lanza un objeto y toca para seleccionar · dos dedos desplazan, o sobre el objeto seleccionado cambian su parámetro · pellizca para hacer zoom · mantén pulsado para ver una ayuda
help-keys = Teclas: Tab seleccionar · flechas/RePág/AvPág mover (o girar) · Mayús+flechas desplazar · T apuntar, Intro lanzar · P, [ ] parámetro · Espacio pausa · R reiniciar · , . línea de tiempo · N/B paso · +/- zoom · F12 captura · F6 panel · W cronómetro · K punto de medida · D descripción de la escena · Cmd+O abrir · Esc deseleccionar
keys-in-panel = Teclado: panel (Tab, flechas, Espacio, Intro). F6 o Esc: volver a la vista 3D
edit-session = Editar sesión
edit-session-hint = Corrige parámetros, textos de los pasos, cuestionarios, etiquetas de confianza y fuentes, o edita la especificación en bruto
editor-title = Editor de sesión
editor-form = Formulario
editor-json = JSON de la especificación
editor-fix-json-first = El JSON de la especificación no se puede leer; corrígelo primero en la pestaña JSON de la especificación.
editor-json-error = El JSON de la especificación no se puede leer: { $error }
editor-invalid = Corrige esto antes de aplicar:
editor-valid = Válido: listo para aplicar.
editor-apply = Aplicar
editor-apply-save = Aplicar y guardar
editor-close = Cerrar
editor-applied = Se aplicaron tus cambios
editor-session-title = Título
editor-params = Parámetros
editor-min = mín.
editor-max = máx.
editor-default = por defecto
editor-unit = unidad
editor-steps = Pasos
editor-step = Paso { $n }
editor-quizzes = Cuestionarios
editor-question = Pregunta
editor-answer = Respuesta
editor-tolerance = Tolerancia
editor-setup = Preparación
editor-observable = Magnitud observada
editor-labels = Etiquetas de confianza y fuentes
editor-source = Fuente
editor-quote = Cita
editor-remove-link = Quitar fuente
editor-source-tab = Documento
editor-source-note = Las correcciones se guardan junto al documento y se vuelven a aplicar cada vez que se abre.
editor-save-corrections = Guardar correcciones y volver a abrir
editor-remove-node = Quitar (extraído por error)
editor-latex = LaTeX
editor-latex-unparsed = Esta ecuación está fuera del subconjunto de LaTeX admitido, así que no se puede graficar ni simular.
editor-symbol = Símbolo
editor-value = valor
editor-saved-corrections = Correcciones guardadas
editor-undo = Deshacer
corrections-save-failed = No se pudieron guardar las correcciones: { $error }
equations = Ecuaciones
equation-time = t = { $t } s
equation-diffusion-time = tiempo simulado { $t } s
run-it = Ejecutarla
run-it-hint = Ejecuta esta ecuación diferencial como una simulación
arch-equation = Ecuaciones en marcha
model = Modelo
model-capacitor-voltage = tensión del condensador
model-current = corriente
model-gas-pressure = Presión por los choques con las paredes: { $p } Pa (± { $se }); ley de los gases ideales NkT/V: { $ideal } Pa
model-gas-temperature = Temperatura según la rapidez de los átomos: { $t } K
model-circuit-now = t = { $t } s: condensador { $v } V, corriente { $i } A
model-circuit-tau = Constante de tiempo RC = { $tau } s
model-circuit-period = Período natural 2π√(LC) = { $period } s
model-packet = Probabilidad total { $norm }, posición media { $x }, anchura { $w } (unidades naturales)
arch-electromagnetism = Electromagnetismo
arch-thermodynamics = Gases y calor
arch-circuits = Circuitos
arch-kinetics = Cinética de reacciones
arch-quantum = Cuántica
tools = Herramientas: regla, transportador, cronómetro
tool-off = Desactivado
tool-ruler = Regla
tool-protractor = Transportador
tool-hint = Haz clic en objetos o en el suelo para colocar puntos (o selecciona con Tab y pulsa K). El primer punto del transportador es el vértice.
ruler-reading = Distancia: { $d } m
protractor-reading = Ángulo: { $a }°
stopwatch-start = Iniciar cronómetro
stopwatch-stop = Detener cronómetro
stopwatch-reset = Reiniciar
stopwatch-reading = { $t } s (tiempo simulado)
quiz-heading = Ponte a prueba
quiz-check = Comprobar
quiz-right = Correcto.
quiz-wrong = No exactamente: inténtalo de nuevo, o cambia un parámetro y observa.
quiz-your-answer = Tu respuesta
quiz-right-value = Correcto: { $answer }.
quiz-not-yet = Todavía no: mídelo en la escena o calcúlalo con las ecuaciones.
quiz-prediction = Tu predicción (escríbela antes de ejecutar)
quiz-reveal = Revelar: ejecutar
quiz-watch = Ahora observa: { $what }. ¿Acertaste tu predicción?
graph-heading = Cambia X, observa Y
graph-change = Cambiar
graph-watch = Observar
graph-plot = Graficar
graph-nothing = Nada que graficar: esa magnitud no se pudo medir en este intervalo.
graph-hint = La línea amarilla es el valor actual. Haz clic en la gráfica para fijarlo.
describe-heading = Descripción de la escena (para lectores de pantalla; D)
describe-title = { $title }: { $kind }.
describe-step = Paso { $k } de { $n }: { $text }
describe-paused = En pausa en t = { $t } s.
describe-running = En marcha, t = { $t } s.
describe-at-rest = en reposo
describe-rising = subiendo a { $v } m/s
describe-falling = cayendo a { $v } m/s
describe-moving = moviéndose a { $v } m/s
describe-selected = (seleccionado)
describe-body = { $name } { $sel }: x { $x } m, altura { $y } m, z { $z } m, { $motion }.
describe-more = Y { $n } objetos más.
describe-rod = { $b } cuelga de { $a } a { $deg }° de la vertical.
describe-particles = { $n } partículas, altura media { $h } m.
describe-diffusion = El pulso se ha extendido: su pico es el { $peak } % del inicial.
describe-axes = Ejes: { $x } de izquierda a derecha, { $y } hacia arriba, { $z } de delante hacia atrás.
describe-map = Un mapa conceptual de { $n } ideas con { $links } enlaces; { $eqs } de ellas son ecuaciones.
describe-map-selected = Seleccionado: { $label } ({ $kind }), enlazado con { $linked }.
describe-map-hint = Pulsa Tab para moverte entre las ideas.
describe-grade = Calidad de la física: { $grade }.
library-heading = Biblioteca ({ $n })
library-search = Buscar
library-search-hint = título, tema o ecuación
library-none = No hay coincidencias.
library-progress = (paso { $step }/{ $steps }, cuestionarios { $right }/{ $quizzes })
library-missing = { $path } ya no está ahí.
battery-mode = Ahorro de batería (30 fotogramas por segundo)
battery-mode-hint = Se activa al inicio cuando el ordenador funciona con batería.
equation-lagging = Va más lento que el tiempo real en este ordenador; los resultados no cambian.

## Ecuaciones leídas en voz alta (descripción de la escena)
math-plus = más
math-minus = menos
math-over = sobre
math-squared = al cuadrado
math-cubed = al cubo
math-power = elevado a
math-sqrt = raíz cuadrada de
math-of = de
math-sub = sub
math-pi = pi
