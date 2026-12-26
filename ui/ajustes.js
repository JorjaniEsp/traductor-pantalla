const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

function nota(el, texto, clase = "") {
  el.textContent = texto;
  el.className = `nota ${clase}`;
}

async function cargar() {
  const a = await invoke("ajustes_leer");
  $("quitar").hidden = !a.tiene_clave;
  $("clave").placeholder = a.tiene_clave ? "Ya hay una clave guardada" : "Pegá tu clave acá";
  nota($("r-clave"), a.tiene_clave
    ? "Está en el Administrador de credenciales de Windows."
    : "Se crea gratis en aistudio.google.com, en «Get API key» (obtener clave).");
  $("modelo").value = a.config.modelo;
  $("al-soltar").checked = a.config.traducir_al_soltar;
  $("inicio").checked = a.inicio;
  $("guardadas").textContent = a.guardadas
    ? `${a.guardadas} en esta computadora. Salen al instante, sin gastar cuota`
    : "Ninguna todavía";
  $("borrar").disabled = !a.guardadas;
  $("a-pantalla").textContent = a.config.atajo_pantalla;
  $("a-texto").textContent = a.config.atajo_texto;
  $("ocupados").hidden = !a.atajos_ocupados.length;
  $("ocupados").textContent = `Otro programa ya usa ${a.atajos_ocupados.join(" y ")}. Cerralo y volvé a abrir el traductor.`;
}

function alEnviar(formulario, resultado, accion) {
  formulario.addEventListener("submit", async (e) => {
    e.preventDefault();
    const boton = formulario.querySelector(".fila button");
    boton.disabled = true;
    nota(resultado, "Comprobando con Google…");
    try {
      nota(resultado, await accion(), "bien");
    } catch (error) {
      nota(resultado, String(error), "error");
    }
    boton.disabled = false;
  });
}

alEnviar($("f-clave"), $("r-clave"), async () => {
  await invoke("ajustes_clave", { clave: $("clave").value });
  $("clave").value = "";
  await cargar();
  return "Clave comprobada y guardada. Ya podés traducir.";
});
alEnviar($("f-modelo"), $("r-modelo"), async () => {
  $("modelo").value = await invoke("ajustes_modelo", { modelo: $("modelo").value });
  return "Modelo guardado.";
});
$("quitar").onclick = async () => {
  try { await invoke("ajustes_quitar_clave"); await cargar(); }
  catch (error) { nota($("r-clave"), String(error), "error"); }
};

$("borrar").onclick = async () => {
  const r = $("r-opciones");
  r.hidden = true;
  try { await invoke("ajustes_borrar_memoria"); await cargar(); }
  catch (error) { r.textContent = String(error); r.hidden = false; }
};

for (const [id, comando] of [["al-soltar", "ajustes_al_soltar"], ["inicio", "ajustes_inicio"]]) {
  $(id).addEventListener("change", async (e) => {
    const r = $("r-opciones");
    r.hidden = true;
    try { await invoke(comando, { activo: e.target.checked }); }
    catch (error) { e.target.checked = !e.target.checked; r.textContent = String(error); r.hidden = false; }
  });
}
addEventListener("focus", async () => { if (!$("clave").value) $("inicio").checked = (await invoke("ajustes_leer")).inicio; });
cargar();
