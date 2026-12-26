const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const [titulo, copiar, entrada, carga, traduccion, palabra, fallo, plegado, invertir] =
  ["titulo", "copiar", "entrada", "carga", "traduccion", "palabra", "fallo", "plegado", "invertir"].map($);

let sinFormato = "";
let comoPalabra = false; // lo pedido es una palabra, no una frase
let marcadoSolo = false; // el texto lo marcó la app, no la persona
let destino = ""; // idioma de la última traducción escrita

/** Muestra solo las partes que vinieron. Devuelve false si no hay ninguna. */
function pintarPalabra(texto) {
  const p = {};
  for (const linea of texto.split("\n")) {
    const m = linea.match(/^([TCOPEF]):\s*(.*)$/);
    if (m) p[m[1]] = m[2].trim();
  }
  const poner = (el, valor) => { el.textContent = valor || ""; el.hidden = !valor; };
  poner($("p-traduccion"), p.T);
  poner($("p-detalle"), [p.C, p.O && `también: ${p.O}`].filter(Boolean).join(" · "));
  poner($("p-programacion"), p.P && `En programación: ${p.P[0].toLowerCase()}${p.P.slice(1)}`);
  const [ejemplo, traducido] = $("p-ejemplo").children;
  poner(ejemplo, p.E);
  poner(traducido, p.F);
  $("p-ejemplo").hidden = !p.E;
  sinFormato = p.T || "";
  return !!p.T;
}

function vista({ cargando = false, texto = "", original = "", error = null, listo = false }) {
  // Mientras llega «T:» sigue el indicador de carga. Si al final no vino, se muestra tal cual.
  const hayPalabra = comoPalabra && !!texto && pintarPalabra(texto);
  const plano = texto && !hayPalabra && (!comoPalabra || listo) ? texto : "";
  palabra.hidden = !hayPalabra;
  carga.hidden = !cargando || hayPalabra || !!plano;
  traduccion.hidden = !plano;
  pintarFormato(traduccion, plano, cargando);
  if (!hayPalabra) sinFormato = sinMarcas(plano);
  invertir.hidden = !listo || entrada.hidden || !destino;
  invertir.lastElementChild.textContent = destino === "es" ? "Traducir al inglés" : "Traducir al español";
  pintarFormato($("original"), original);
  plegado.hidden = !listo || !original;
  copiar.hidden = !listo;
  fallo.hidden = !error;
  if (error) {
    $("mensaje").textContent = error.mensaje;
    $("accion").textContent = error.en_ajustes ? "Abrir Ajustes" : "Reintentar";
    $("accion").onclick = () => invoke(error.en_ajustes ? "abrir_ajustes" : "reintentar");
  }
  titulo.textContent = cargando ? "Traduciendo…" : error ? "No se pudo traducir" : !texto ? "Traducir texto" : destino === "es" ? "Al español" : destino === "en" ? "Al inglés" : "Traducción";
}

function modo(esTexto) {
  entrada.hidden = !esTexto;
  plegado.open = false;
}

function medirEntrada() {
  entrada.style.height = "auto";
  entrada.style.height = `${entrada.scrollHeight + 2}px`;
}

listen("escribir", (e) => {
  modo(true);
  destino = "";
  vista({});
  entrada.value = e.payload;
  medirEntrada();
  entrada.focus();
  entrada.select(); // si no era eso, al escribir se reemplaza
  marcadoSolo = true;
  entrada.scrollTop = 0;
});
listen("inicio", (e) => {
  modo(e.payload.texto);
  comoPalabra = !!e.payload.palabra;
  destino = "";
  traduccion.scrollTop = 0;
  vista({ cargando: true });
});
listen("avance", (e) => vista({ cargando: true, texto: e.payload.traduccion }));
listen("fin", (e) => {
  destino = e.payload.destino;
  vista({ texto: e.payload.traduccion, original: e.payload.original, listo: true });
});
listen("fallo", (e) => vista({ error: e.payload }));
listen("vaciar", () => { modo(false); destino = ""; entrada.value = ""; vista({}); });

entrada.addEventListener("input", medirEntrada);
for (const evento of ["input", "pointerdown"]) addEventListener(evento, () => { marcadoSolo = false; });
addEventListener("focus", () => { if (!entrada.hidden) entrada.focus(); });
$("cerrar").onclick = () => invoke("tarjeta_cerrar");

invertir.onclick = () => {
  entrada.focus();
  invoke("traducir_texto", { texto: entrada.value, destino: destino === "es" ? "en" : "es" });
};

let temporizador;
copiar.onclick = async () => {
  await invoke("copiar", { texto: sinFormato });
  copiar.classList.add("copiado");
  clearTimeout(temporizador);
  temporizador = setTimeout(() => copiar.classList.remove("copiado"), 1200);
};

addEventListener("keydown", (e) => {
  if (e.key === "Escape") return void invoke("tarjeta_cerrar");
  if (e.key === "Tab" && !e.shiftKey && e.target === entrada && !invertir.hidden) {
    e.preventDefault();
    return void invertir.click();
  }
  // Sin nada marcado, Ctrl+C copia la traducción.
  if (e.ctrlKey && e.key.toLowerCase() === "c" && !copiar.hidden
      && (marcadoSolo || (!String(getSelection()) && entrada.selectionStart === entrada.selectionEnd))) {
    e.preventDefault();
    return void copiar.click();
  }
  if (e.key !== "Enter" || e.isComposing) return;
  if (e.target === entrada) {
    if (e.shiftKey) return;
    e.preventDefault();
    invoke("traducir_texto", { texto: entrada.value, destino: null });
  } else if (!e.target.closest("button, summary")) {
    invoke("tarjeta_cerrar");
  }
});
addEventListener("contextmenu", (e) => e.preventDefault());

// La ventana mide siempre lo que mide el contenido.
// Se ensancha solo si hay código, hasta que quepa la línea más larga.
const [ANCHO, ANCHO_MAXIMO] = [460, 780];
function anchoIdeal() {
  const lineas = [...traduccion.querySelectorAll("pre code")].map((c) => c.offsetWidth);
  const necesario = Math.max(0, ...lineas) + 26 + 36 + 12; // relleno, márgenes y barra
  return Math.min(Math.max(ANCHO, necesario), ANCHO_MAXIMO);
}

// De a un pedido por vez, para que el último alto sea el que queda.
let midiendo = false;
let otraVez = false;
async function medir() {
  otraVez = true;
  if (midiendo) return;
  midiendo = true;
  let intentos = 0;
  while (otraVez) {
    otraVez = false;
    const alto = Math.ceil($("tarjeta").getBoundingClientRect().height);
    const ancho = anchoIdeal();
    await invoke("tarjeta_medir", { ancho, alto }).catch(() => {});
    // A veces el sistema ignora el cambio: se comprueba y se insiste un par de veces.
    await new Promise((r) => setTimeout(r, 40));
    if ((innerHeight !== alto || innerWidth !== ancho) && ++intentos <= 4) otraVez = true;
  }
  midiendo = false;
}
new ResizeObserver(medir).observe($("tarjeta"));
// Oculta, la ventana todavía no tiene su ancho real: el campo se mide otra vez al mostrarla.
listen("medir", () => { medirEntrada(); medir(); });
addEventListener("resize", medirEntrada);
