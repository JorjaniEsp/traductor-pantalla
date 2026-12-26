const { invoke } = window.__TAURI__.core;
const { listen, emit } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const raiz = document.body;
const [captura, zona, barra] = [$("captura"), $("zona"), $("barra")];

const MINIMO = 10;
const indice = Number(window.__TAURI__.webviewWindow.getCurrentWebviewWindow().label.split("-")[1]);
let version = 0;
let alSoltar = false;
let caja = null; // { x1, y1, x2, y2 } en píxeles de la ventana
let gesto = null;
let enviado = false;

function limpiar() {
  caja = gesto = null;
  pintar();
}

function preparar(datos) {
  if (!datos || datos.version <= version) return;
  version = datos.version;
  alSoltar = datos.al_soltar;
  enviado = false;
  limpiar();
  captura.onload = () => invoke("selector_listo", { indice });
  captura.src = `${window.__TAURI__.core.convertFileSrc(String(indice), "captura")}?v=${version}`;
}

function pintar() {
  raiz.classList.toggle("con-zona", !!caja);
  raiz.classList.toggle("trazando", !!gesto);
  zona.hidden = barra.hidden = !caja;
  if (!caja) return;
  const { x1, y1, x2, y2 } = caja;
  const [ancho, alto] = [x2 - x1, y2 - y1];
  Object.assign(zona.style, { left: `${x1}px`, top: `${y1}px`, width: `${ancho}px`, height: `${alto}px` });
  zona.classList.toggle("angosta", ancho < 90);
  zona.classList.toggle("baja", alto < 90);
  zona.classList.toggle("chica", Math.min(ancho, alto) < 60);
  if (gesto) return;

  // La barra va debajo; si no cabe, encima; y si tampoco, adentro.
  const [bw, bh, aire] = [barra.offsetWidth, barra.offsetHeight, 16];
  let y = y2 + aire;
  if (y + bh > innerHeight - 8) y = y1 - aire - bh;
  if (y < 8) y = y2 - aire - bh;
  const x = Math.min(Math.max((x1 + x2 - bw) / 2, 8), innerWidth - bw - 8);
  Object.assign(barra.style, { left: `${x}px`, top: `${y}px` });
}

const limite = (v, max) => Math.min(Math.max(v, 0), max);

raiz.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || e.target.closest("#barra")) return;
  e.preventDefault();
  emit("selector-activo", indice);
  const lado = e.target.dataset?.lado;
  if (lado) gesto = { tipo: "ajustar", lado, base: { ...caja } };
  else if (caja && e.target.closest("#zona")) gesto = { tipo: "mover", base: { ...caja } };
  else gesto = { tipo: "trazar" };
  Object.assign(gesto, { x: e.clientX, y: e.clientY });
  raiz.setPointerCapture(e.pointerId);
});

raiz.addEventListener("pointermove", (e) => {
  if (!gesto) return;
  const [x, y] = [limite(e.clientX, innerWidth), limite(e.clientY, innerHeight)];
  const { base, lado } = gesto;
  if (gesto.tipo === "trazar") {
    caja = ordenar(gesto.x, gesto.y, x, y);
  } else if (gesto.tipo === "mover") {
    const dx = Math.min(Math.max(e.clientX - gesto.x, -base.x1), innerWidth - base.x2);
    const dy = Math.min(Math.max(e.clientY - gesto.y, -base.y1), innerHeight - base.y2);
    caja = { x1: base.x1 + dx, y1: base.y1 + dy, x2: base.x2 + dx, y2: base.y2 + dy };
  } else {
    caja = ordenar(
      lado.endsWith("o") ? x : base.x1,
      lado.startsWith("n") ? y : base.y1,
      lado.endsWith("e") ? x : base.x2,
      lado.startsWith("s") ? y : base.y2,
    );
  }
  pintar();
});

raiz.addEventListener("pointerup", () => {
  if (!gesto) return;
  const trazo = gesto.tipo === "trazar";
  gesto = null;
  if (caja && (caja.x2 - caja.x1 < MINIMO || caja.y2 - caja.y1 < MINIMO)) caja = null;
  pintar();
  if (trazo && alSoltar) confirmar();
});

function ordenar(xa, ya, xb, yb) {
  return { x1: Math.min(xa, xb), y1: Math.min(ya, yb), x2: Math.max(xa, xb), y2: Math.max(ya, yb) };
}

function confirmar() {
  if (!caja || enviado) return;
  enviado = true;
  const { x1, y1, x2, y2 } = caja;
  invoke("selector_confirmar", {
    indice,
    zona: { x: x1 / innerWidth, y: y1 / innerHeight, ancho: (x2 - x1) / innerWidth, alto: (y2 - y1) / innerHeight },
  });
}
const cancelar = () => invoke("selector_cancelar");

$("traducir").onclick = confirmar;
$("cancelar").onclick = cancelar;
zona.ondblclick = confirmar;
addEventListener("keydown", (e) => {
  if (e.key === "Escape") cancelar();
  if (e.key === "Enter") { e.preventDefault(); confirmar(); }
});
addEventListener("contextmenu", (e) => { e.preventDefault(); cancelar(); });

listen("captura", (e) => { if (e.payload.indice === indice) preparar(e.payload); });
listen("limpiar", () => { limpiar(); captura.onload = null; captura.removeAttribute("src"); });
// Con varios monitores solo hay una zona a la vez.
listen("selector-activo", (e) => { if (e.payload !== indice) limpiar(); });
invoke("selector_pendiente", { indice }).then(preparar);
