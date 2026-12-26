// Muestra texto con `código` y bloques ``` con colores parecidos a los de IntelliJ.
// Todo se hace acá, sin llamadas extra, y siempre como texto: nunca se inserta HTML.

const palabras = (t) => new Set(t.split(" "));
const JAVA = "abstract assert boolean break byte case catch char class continue default do double else enum extends final finally float for if implements import instanceof int interface long native new null package private protected public record return sealed permits short static strictfp super switch synchronized this throw throws transient true false try var void volatile while yield";
const JS = "async await break case catch class const continue debugger default delete do else enum export extends false finally for from function get if implements import in instanceof interface let new null of private protected public readonly return set static super switch this throw true try type typeof undefined var void while with yield as";
const RESERVADAS = {
  java: palabras(JAVA),
  js: palabras(JS),
  python: palabras("and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield match case self"),
  sql: palabras("select from where and or not null insert into values update set delete create alter drop table view index primary key foreign references join left right inner outer full cross on group by order having limit offset distinct as union all exists between like in is case when then else end constraint default unique check begin commit rollback declare procedure function trigger returns return if int integer varchar char text date datetime decimal boolean asc desc with"),
  bash: palabras("if then else elif fi for while until do done case esac in function return exit export local readonly source echo cd sudo"),
  otro: palabras(`${JAVA} ${JS} fn mut impl pub use mod match struct trait func go defer range map chan using namespace string bool foreach out ref internal override virtual echo array php unsigned signed sizeof typedef`),
};
const ALIAS = {
  java: "java", kotlin: "otro", javascript: "js", js: "js", jsx: "js", ts: "js", tsx: "js", typescript: "js",
  python: "python", py: "python", sql: "sql", mysql: "sql", postgresql: "sql", plsql: "sql",
  bash: "bash", sh: "bash", shell: "bash", zsh: "bash", powershell: "bash", dockerfile: "bash", yaml: "bash", yml: "bash", properties: "bash", toml: "bash",
  html: "html", xml: "html", svg: "html", json: "json",
};

const CADENA = String.raw`"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?`;
const COMENTARIO = {
  python: String.raw`#[^\n]*`,
  bash: String.raw`(?<![\w$])#[^\n]*`,
  sql: String.raw`--[^\n]*|/\*[\s\S]*?(?:\*/|$)`,
};
const EN_C = String.raw`//[^\n]*|/\*[\s\S]*?(?:\*/|$)`;

function colorear(codigo, lenguaje, destino) {
  const tipo = ALIAS[lenguaje.toLowerCase()] ?? "otro";
  const poner = (texto, clase) => {
    if (!clase) return destino.append(texto);
    const s = document.createElement("span");
    s.className = clase;
    s.textContent = texto;
    destino.append(s);
  };

  if (tipo === "html") {
    const re = new RegExp(String.raw`(<!--[\s\S]*?(?:-->|$))|(</?[\w:-]+|/?>)|([\w:-]+)(?==)|(${CADENA})`, "g");
    return recorrer(codigo, re, poner, (m) => (m[1] ? "c-com" : m[2] ? "c-res" : m[3] ? "c-est" : "c-cad"));
  }

  const triple = tipo === "python" || tipo === "java" ? String.raw`"""[\s\S]*?(?:"""|$)|` : "";
  const plantilla = tipo === "js" ? "|`(?:\\\\.|[^`\\\\])*`?" : "";
  const re = new RegExp(
    `(${COMENTARIO[tipo] ?? EN_C})|(${triple}${CADENA}${plantilla})|(@[A-Za-z_]\\w*)|(\\b\\d[\\w.]*\\b)|([A-Za-z_$][\\w$]*)`, "g");
  const reservadas = RESERVADAS[tipo] ?? RESERVADAS.otro;

  recorrer(codigo, re, poner, (m) => {
    const antes = codigo.slice(0, m.index);
    const despues = codigo.slice(m.index + m[0].length);
    if (m[1]) return "c-com";
    if (m[2]) return tipo === "json" && /^\s*:/.test(despues) ? "c-est" : "c-cad";
    if (m[3]) return "c-ano";
    if (m[4]) return "c-num";
    const palabra = tipo === "sql" ? m[5].toLowerCase() : m[5];
    if (reservadas.has(palabra) && !/\.\s*$/.test(antes)) return "c-res";
    const llamada = /^\s*\(/.test(despues);
    // Clase.metodo( y Clase.campo son estáticos: en cursiva, como en el editor.
    if (/(?:^|[^\w.])[A-Z]\w*\.$/.test(antes)) return llamada ? "c-lla" : /^[A-Z]/.test(m[5]) ? "" : "c-est c-lla";
    // Declaración: un tipo o «function/def/fn» justo antes del nombre.
    if (llamada && /(?:[\w>\]]\s+)$/.test(antes) && !/\b(?:new|return|else|throw|await|in|and|or|not|case|yield|values|into|from|where)\s+$/i.test(antes)) return "c-met";
    return "";
  });
}

function recorrer(codigo, re, poner, clase) {
  let fin = 0;
  for (const m of codigo.matchAll(re)) {
    if (m.index > fin) poner(codigo.slice(fin, m.index));
    poner(m[0], clase(m));
    fin = m.index + m[0].length;
  }
  if (fin < codigo.length) poner(codigo.slice(fin));
}

/** Quita la sangría que comparten todas las líneas. */
function sinSangria(lineas) {
  const llenas = lineas.filter((l) => l.trim());
  const comun = Math.min(...llenas.map((l) => l.match(/^ */)[0].length), 99);
  return lineas.map((l) => l.slice(comun)).join("\n").replace(/^\n+|\s+$/g, "");
}

function separarBloques(texto, parcial) {
  if (parcial) texto = texto.replace(/(^|\n)[ \t]*`{1,2}$/, "$1");
  const bloques = [];
  let lineas = [];
  let codigo = null; // lenguaje del bloque abierto
  const cerrar = () => {
    const contenido = codigo === null ? lineas.join("\n").trim() : sinSangria(lineas.map((l) => l.replaceAll("\t", "    ")));
    if (contenido) bloques.push({ codigo, texto: contenido });
    lineas = [];
  };
  for (const linea of texto.split("\n")) {
    const cerca = linea.match(/^\s*```\s*([\w+#-]*)\s*$/);
    if (!cerca) { lineas.push(linea); continue; }
    cerrar();
    codigo = codigo === null ? cerca[1] : null;
  }
  cerrar();
  return bloques;
}

function pintarFormato(destino, texto, parcial = false) {
  const piezas = separarBloques(texto, parcial).map((b) => {
    if (b.codigo !== null) {
      const pre = document.createElement("pre");
      const code = document.createElement("code");
      colorear(b.texto, b.codigo, code);
      pre.append(code);
      return pre;
    }
    const p = document.createElement("p");
    b.texto.split("`").forEach((trozo, i, todos) => {
      const impar = i % 2 === 1;
      const cerrado = i < todos.length - 1;
      if (impar && (cerrado || parcial)) {
        if (!trozo) return;
        const code = document.createElement("code");
        code.textContent = trozo;
        p.append(code);
      } else {
        p.append(impar ? `\`${trozo}` : trozo);
      }
    });
    return p;
  });
  destino.replaceChildren(...piezas);
}

/** El texto sin las marcas de formato, para copiarlo. */
function sinMarcas(texto) {
  return separarBloques(texto, false)
    .map((b) => (b.codigo !== null ? b.texto : b.texto.replace(/`([^`]*)`/g, "$1")))
    .join("\n\n");
}
