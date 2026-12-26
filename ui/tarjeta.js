const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const [titulo, copiar, entrada, carga, traduccion, fallo, plegado] =
  ["titulo", "copiar", "entrada", "carga", "traduccion", "fallo", "plegado"].map($);

function vista({ cargando = false, texto = "", original = "", error = null, listo = false }) {
  carga.hidden = !cargando || !!texto;
  traduccion.hidden = !texto;
  traduccion.textContent = texto;
  $("original").textContent = original;
  plegado.hidden = !listo || !original;
  copiar.hidden = !listo;
  fallo.hidden = !error;
  if (error) {
    $("mensaje").textContent = error.mensaje;
    $("accion").textContent = error.en_ajustes ? "Abrir Ajustes" : "Reintentar";
    $("accion").onclick = () => invoke(error.en_ajustes ? "abrir_ajustes" : "reintentar");
  }
  titulo.textContent = cargando ? "Traduciendo…" : error ? "No se pudo traducir" : texto ? "Traducción" : "Traducir texto";
}

function modo(esTexto) {
  entrada.hidden = !esTexto;
  plegado.open = false;
}

function medirEntrada() {
  entrada.style.height = "auto";
  entrada.style.height = `${entrada.scrollHeight + 2}px`;
}

listen("escribir", () => {
  modo(true);
  vista({});
  entrada.value = "";
  medirEntrada();
  entrada.focus();
});
listen("inicio", (e) => { modo(e.payload.texto); traduccion.scrollTop = 0; vista({ cargando: true }); });
listen("avance", (e) => vista({ cargando: true, texto: e.payload.traduccion }));
listen("fin", (e) => vista({ texto: e.payload.traduccion, original: e.payload.original, listo: true }));
listen("fallo", (e) => vista({ error: e.payload }));
listen("vaciar", () => { modo(false); vista({}); });

entrada.addEventListener("input", medirEntrada);
addEventListener("focus", () => { if (!entrada.hidden) entrada.focus(); });
$("cerrar").onclick = () => invoke("tarjeta_cerrar");

let temporizador;
copiar.onclick = async () => {
  await invoke("copiar", { texto: traduccion.textContent });
  copiar.classList.add("copiado");
  clearTimeout(temporizador);
  temporizador = setTimeout(() => copiar.classList.remove("copiado"), 1200);
};

addEventListener("keydown", (e) => {
  if (e.key === "Escape") return void invoke("tarjeta_cerrar");
  if (e.key !== "Enter" || e.isComposing) return;
  if (e.target === entrada) {
    if (e.shiftKey) return;
    e.preventDefault();
    invoke("traducir_texto", { texto: entrada.value });
  } else if (!e.target.closest("button, summary")) {
    invoke("tarjeta_cerrar");
  }
});
addEventListener("contextmenu", (e) => e.preventDefault());

// La ventana mide siempre lo que mide el contenido.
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
    await invoke("tarjeta_alto", { alto }).catch(() => {});
    // A veces el sistema ignora el cambio: se comprueba y se insiste un par de veces.
    await new Promise((r) => setTimeout(r, 40));
    if (innerHeight !== alto && ++intentos <= 4) otraVez = true;
  }
  midiendo = false;
}
new ResizeObserver(medir).observe($("tarjeta"));
listen("medir", medir);
